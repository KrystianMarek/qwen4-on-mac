//! Quake 1 BSP v29 binary format parser.
//!
//! Parses the classic `.bsp` (version 29) layout: a 4-byte version, then 15
//! lump directory entries (`filelen: i32`, `fileoff: i32`), followed by the
//! lump data. All parsing is bounds-checked and never trusts offsets or
//! counts from the file: every read validates against the lump slice first.
//!
//! Also provides [`bsp_builder`] helpers to synthesize valid in-memory BSP
//! v29 buffers for round-trip unit tests.
//!
//! Structured lump layouts (canonical Quake `qdata.h`):
//! - vertex_t: 3 x f32 = 12 bytes
//! - dplane_t: normal (3 x f32) + dist (f32) = 16 bytes
//! - survedge_t (dedge_t index): i32 = 4 bytes (negative = reversed edge)
//! - dface_t: firstedge, numedges, texture (i32), styles[10] (u32),
//!   vindex, orig_face, info (i32) = 64 bytes
//! - dmodel_t: mins (3 x f32), maxs (3 x f32), origin (3 x f32),
//!   headnode, firstface, numfaces (i32) = 48 bytes

/// Quake BSP magic/version number (little-endian i32 at offset 0).
pub const BSP_VERSION: i32 = 29;

/// The 15 standard Quake v29 lumps, in directory order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Lump {
    Entities = 0,
    Plans = 1,
    Textures = 2,
    Vertices = 3,
    Faces = 4,
    Lights = 5,
    AasBuildIds = 6,
    AasBuildSensorSet = 7,
    AasBuildSensorFaceSet = 8,
    AasBuildNodesView = 9,
    AasBuildNodesWalk = 10,
    AasBuildNodesRun = 11,
    Models = 12,
    Brushes = 13,
    SurfaceEdges = 14,
}

impl Lump {
    /// All lumps in directory order.
    pub const ALL: [Lump; 15] = [
        Lump::Entities,
        Lump::Plans,
        Lump::Textures,
        Lump::Vertices,
        Lump::Faces,
        Lump::Lights,
        Lump::AasBuildIds,
        Lump::AasBuildSensorSet,
        Lump::AasBuildSensorFaceSet,
        Lump::AasBuildNodesView,
        Lump::AasBuildNodesWalk,
        Lump::AasBuildNodesRun,
        Lump::Models,
        Lump::Brushes,
        Lump::SurfaceEdges,
    ];

    /// Directory index of this lump.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Human-readable lump name (for error messages).
    pub const fn name(self) -> &'static str {
        match self {
            Lump::Entities => "entities",
            Lump::Plans => "planes",
            Lump::Textures => "textures",
            Lump::Vertices => "vertices",
            Lump::Faces => "faces",
            Lump::Lights => "lights",
            Lump::AasBuildIds => "aas_build_ids",
            Lump::AasBuildSensorSet => "aas_build_sensor_set",
            Lump::AasBuildSensorFaceSet => "aas_build_sensor_face_set",
            Lump::AasBuildNodesView => "aas_build_nodes_view",
            Lump::AasBuildNodesWalk => "aas_build_nodes_walk",
            Lump::AasBuildNodesRun => "aas_build_nodes_run",
            Lump::Models => "models",
            Lump::Brushes => "brushes",
            Lump::SurfaceEdges => "surfedges",
        }
    }
}

/// A lump directory entry: byte length and file offset of the lump data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LumpDir {
    /// Byte length of the lump.
    pub file_len: i32,
    /// Byte offset of the lump within the file.
    pub file_off: i32,
}

/// A parsed BSP vertex (world space, Quake units).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

/// A parsed BSP plane: normal (3 floats) + distance (1 float).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    pub normal: [f32; 3],
    pub dist: f32,
}

/// A parsed BSP surfedge: edge index with sign (negative = reversed edge).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfEdge {
    /// Edge index; the sign bit indicates a reversed edge.
    pub index: i32,
}

impl SurfEdge {
    /// True when this surfedge references a reversed edge.
    pub const fn is_reversed(self) -> bool {
        self.index < 0
    }

    /// Absolute edge index (sign stripped).
    pub const fn edge_index(self) -> u32 {
        self.index.unsigned_abs()
    }
}

/// A parsed BSP face (canonical 64-byte `dface_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Face {
    /// First surfedge index into the surfedges lump.
    pub first_edge: u32,
    /// Number of surfedges.
    pub num_edges: u32,
    /// Texture info lump index (into the texture lumps).
    pub texture: u32,
    /// Sampling side flags (0.25/0.5/1.0 scale + flip u/v bits).
    pub styles: [u32; 10],
    /// VIndex lightmap info (lightmap index + shift).
    pub vindex: u32,
    /// Original face index in the source map.
    pub orig_face: u32,
    /// Game logic info index.
    pub info: u32,
}

/// A parsed BSP model (world spawn or entity model, 48-byte `dmodel_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    /// Bounding box min corner.
    pub mins: [f32; 3],
    /// Bounding box max corner.
    pub maxs: [f32; 3],
    /// Origin point.
    pub origin: [f32; 3],
    /// Head node index (leaf/node separator in the BSP tree).
    pub head_node: i32,
    /// First face index in the faces lump.
    pub first_face: i32,
    /// Number of faces.
    pub num_faces: i32,
}

/// A parsed BSP v29 file.
#[derive(Debug, Clone, PartialEq)]
pub struct Bsp {
    /// The 15 lump directory entries (index = [`Lump::index`]).
    pub lumps: [LumpDir; 15],
    /// Raw lump data, indexed by [`Lump`].
    pub data: [Vec<u8>; 15],
}

/// Errors that can occur while parsing a BSP file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BspError {
    /// File is shorter than the fixed header (version + 15 lump entries).
    TooShort,
    /// Version field is not 29.
    BadVersion(i32),
    /// A lump entry has a negative length or offset.
    NegativeLumpEntry { lump: &'static str },
    /// A lump's data range falls outside the file.
    LumpOutOfBounds { lump: &'static str },
    /// A structured lump (vertices/faces/...) is truncated or misaligned.
    TruncatedLump { lump: &'static str },
}

impl std::fmt::Display for BspError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooShort => write!(f, "BSP file too short for header"),
            Self::BadVersion(v) => {
                write!(f, "unexpected BSP version {v} (expected {BSP_VERSION})")
            }
            Self::NegativeLumpEntry { lump } => {
                write!(f, "negative length/offset for lump {lump}")
            }
            Self::LumpOutOfBounds { lump } => write!(f, "lump {lump} data outside file bounds"),
            Self::TruncatedLump { lump } => write!(f, "lump {lump} truncated or misaligned"),
        }
    }
}

impl std::error::Error for BspError {}

/// Parse a raw BSP v29 byte buffer.
///
/// Bounds-checks every lump range and structured lump before reading; any
/// violation yields a [`BspError`] rather than a panic or UB.
pub fn parse_bsp(bytes: &[u8]) -> Result<Bsp, BspError> {
    // Fixed header: version (4 bytes) + 15 * (len: i32, off: i32) = 124 bytes.
    const HEADER_LEN: usize = 4 + 15 * 8;
    if bytes.len() < HEADER_LEN {
        return Err(BspError::TooShort);
    }

    let version = read_i32(bytes, 0).map_err(|_| BspError::TooShort)?;
    if version != BSP_VERSION {
        return Err(BspError::BadVersion(version));
    }

    let mut lumps = [LumpDir {
        file_len: 0,
        file_off: 0,
    }; 15];
    for (i, lump) in Lump::ALL.iter().enumerate() {
        let off = 4 + i * 8;
        let file_len = read_i32(bytes, off).map_err(|_| BspError::TooShort)?;
        let file_off = read_i32(bytes, off + 4).map_err(|_| BspError::TooShort)?;
        if file_len < 0 || file_off < 0 {
            return Err(BspError::NegativeLumpEntry { lump: lump.name() });
        }
        lumps[i] = LumpDir { file_len, file_off };
    }

    // Validate + extract each lump's data slice.
    let mut data: [Vec<u8>; 15] = Default::default();
    for (i, lump) in Lump::ALL.iter().enumerate() {
        let dir = lumps[i];
        let start = dir.file_off as usize;
        let end = start
            .checked_add(dir.file_len as usize)
            .ok_or(BspError::LumpOutOfBounds { lump: lump.name() })?;
        if end > bytes.len() {
            return Err(BspError::LumpOutOfBounds { lump: lump.name() });
        }
        data[i] = bytes[start..end].to_vec();
    }

    let bsp = Bsp { lumps, data };

    // Validate structured lumps so callers can trust parsed geometry.
    validate_lumps(&bsp)?;

    Ok(bsp)
}

fn read_i32(bytes: &[u8], off: usize) -> Result<i32, BspError> {
    let slice = bytes
        .get(off..off + 4)
        .ok_or(BspError::TruncatedLump { lump: "header" })?;
    Ok(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u32(bytes: &[u8], off: usize) -> Result<u32, BspError> {
    Ok(read_i32(bytes, off)? as u32)
}

/// Validate that structured lumps are long enough and internally consistent.
fn validate_lumps(bsp: &Bsp) -> Result<(), BspError> {
    // Element lumps must be whole multiples of their element size.
    for (lump, stride) in [
        (Lump::Vertices, 12usize),
        (Lump::Plans, 16),
        (Lump::SurfaceEdges, 4),
        (Lump::Faces, 64),
        (Lump::Models, 48),
    ] {
        if !bsp.data[lump.index()].len().is_multiple_of(stride) {
            return Err(BspError::TruncatedLump { lump: lump.name() });
        }
    }

    // Every face must reference surfedges that exist.
    let surfedge_count = bsp.data[Lump::SurfaceEdges.index()].len() / 4;
    let face_count = bsp.data[Lump::Faces.index()].len() / 64;
    for i in 0..face_count {
        let off = i * 64;
        let first_edge = read_u32(&bsp.data[Lump::Faces.index()], off)?;
        let num_edges = read_u32(&bsp.data[Lump::Faces.index()], off + 4)?;
        let end = first_edge
            .checked_add(num_edges)
            .ok_or(BspError::TruncatedLump { lump: "faces" })?;
        if end as usize > surfedge_count {
            return Err(BspError::TruncatedLump { lump: "faces" });
        }
    }

    Ok(())
}

impl Bsp {
    /// Number of vertices in the vertices lump.
    pub fn vertex_count(&self) -> usize {
        self.data[Lump::Vertices.index()].len() / 12
    }

    /// Number of planes in the planes lump.
    pub fn plane_count(&self) -> usize {
        self.data[Lump::Plans.index()].len() / 16
    }

    /// Number of faces in the faces lump.
    pub fn face_count(&self) -> usize {
        self.data[Lump::Faces.index()].len() / 64
    }

    /// Number of surfedges in the surfedges lump.
    pub fn surfedge_count(&self) -> usize {
        self.data[Lump::SurfaceEdges.index()].len() / 4
    }

    /// Number of models in the models lump.
    pub fn model_count(&self) -> usize {
        self.data[Lump::Models.index()].len() / 48
    }

    /// Read vertex `i` from the vertices lump.
    pub fn vertex(&self, i: usize) -> Option<Vertex> {
        let off = i.checked_mul(12)?;
        let data = self.data[Lump::Vertices.index()].get(off..off + 12)?;
        Some(Vertex {
            x: f32::from_le_bytes([data[0], data[1], data[2], data[3]]),
            y: f32::from_le_bytes([data[4], data[5], data[6], data[7]]),
            z: f32::from_le_bytes([data[8], data[9], data[10], data[11]]),
        })
    }

    /// Read plane `i` from the planes lump.
    pub fn plane(&self, i: usize) -> Option<Plane> {
        let off = i.checked_mul(16)?;
        let data = self.data[Lump::Plans.index()].get(off..off + 16)?;
        Some(Plane {
            normal: [
                f32::from_le_bytes([data[0], data[1], data[2], data[3]]),
                f32::from_le_bytes([data[4], data[5], data[6], data[7]]),
                f32::from_le_bytes([data[8], data[9], data[10], data[11]]),
            ],
            dist: f32::from_le_bytes([data[12], data[13], data[14], data[15]]),
        })
    }

    /// Read surfedge `i` from the surfedges lump.
    pub fn surfedge(&self, i: usize) -> Option<SurfEdge> {
        let off = i.checked_mul(4)?;
        let data = self.data[Lump::SurfaceEdges.index()].get(off..off + 4)?;
        Some(SurfEdge {
            index: i32::from_le_bytes([data[0], data[1], data[2], data[3]]),
        })
    }

    /// Read face `i` from the faces lump (64-byte `dface_t`).
    pub fn face(&self, i: usize) -> Option<Face> {
        let off = i.checked_mul(64)?;
        let data = self.data[Lump::Faces.index()].get(off..off + 64)?;
        let mut styles = [0u32; 10];
        for (s, chunk) in styles.iter_mut().zip(data[12..52].chunks(4)) {
            *s = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        Some(Face {
            first_edge: u32::from_le_bytes([data[0], data[1], data[2], data[3]]),
            num_edges: u32::from_le_bytes([data[4], data[5], data[6], data[7]]),
            texture: u32::from_le_bytes([data[8], data[9], data[10], data[11]]),
            styles,
            vindex: u32::from_le_bytes([data[52], data[53], data[54], data[55]]),
            orig_face: u32::from_le_bytes([data[56], data[57], data[58], data[59]]),
            info: u32::from_le_bytes([data[60], data[61], data[62], data[63]]),
        })
    }

    /// Read model `i` from the models lump (48-byte `dmodel_t`).
    pub fn model(&self, i: usize) -> Option<Model> {
        let off = i.checked_mul(48)?;
        let data = self.data[Lump::Models.index()].get(off..off + 48)?;
        let v3 = |o: usize| {
            [
                f32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]),
                f32::from_le_bytes([data[o + 4], data[o + 5], data[o + 6], data[o + 7]]),
                f32::from_le_bytes([data[o + 8], data[o + 9], data[o + 10], data[o + 11]]),
            ]
        };
        let i32_at =
            |o: usize| i32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]);
        Some(Model {
            mins: v3(0),
            maxs: v3(12),
            origin: v3(24),
            head_node: i32_at(36),
            first_face: i32_at(40),
            num_faces: i32_at(44),
        })
    }

    /// Parse the entities lump as a NUL-terminated (or whole-blob) string.
    pub fn entities_string(&self) -> Option<&str> {
        let blob = &self.data[Lump::Entities.index()];
        let end = blob.iter().position(|&b| b == 0).unwrap_or(blob.len());
        std::str::from_utf8(&blob[..end]).ok()
    }
}

/// Builder for synthesizing valid in-memory BSP v29 buffers (unit tests).
pub mod bsp_builder {
    use super::{BSP_VERSION, Lump, LumpDir};

    /// A minimal BSP v29 file under construction.
    #[derive(Debug, Default)]
    pub struct BspBuilder {
        lumps: [Vec<u8>; 15],
    }

    impl BspBuilder {
        /// Start an empty builder.
        pub fn new() -> Self {
            Self::default()
        }

        /// Set the raw bytes of a lump.
        pub fn set_lump(&mut self, lump: Lump, bytes: &[u8]) -> &mut Self {
            self.lumps[lump.index()] = bytes.to_vec();
            self
        }

        /// Append little-endian i32 values to a lump.
        pub fn push_i32s(&mut self, lump: Lump, values: &[i32]) -> &mut Self {
            for v in values {
                self.lumps[lump.index()].extend_from_slice(&v.to_le_bytes());
            }
            self
        }

        /// Append little-endian f32 values to a lump.
        pub fn push_f32s(&mut self, lump: Lump, values: &[f32]) -> &mut Self {
            for v in values {
                self.lumps[lump.index()].extend_from_slice(&v.to_le_bytes());
            }
            self
        }

        /// Serialize to a complete BSP v29 byte buffer with a valid lump
        /// directory (offsets computed after all lump data is laid out).
        #[must_use]
        pub fn build(&self) -> Vec<u8> {
            let mut out = Vec::new();
            out.extend_from_slice(&BSP_VERSION.to_le_bytes());

            // Reserve space for the 15-entry directory; patch offsets later.
            let dir_start = out.len();
            out.extend_from_slice(&[0u8; 15 * 8]);

            let mut dirs = [LumpDir {
                file_len: 0,
                file_off: 0,
            }; 15];
            for (i, lump) in Lump::ALL.iter().enumerate() {
                let data = &self.lumps[lump.index()];
                dirs[i].file_off = out.len() as i32;
                dirs[i].file_len = data.len() as i32;
                out.extend_from_slice(data);
            }

            for (i, dir) in dirs.iter().enumerate() {
                let off = dir_start + i * 8;
                out[off..off + 4].copy_from_slice(&dir.file_len.to_le_bytes());
                out[off + 4..off + 8].copy_from_slice(&dir.file_off.to_le_bytes());
            }

            out
        }
    }

    /// Build a 64-byte face lump entry.
    fn face_bytes(first_edge: i32, num_edges: i32, texture: i32) -> Vec<u8> {
        let mut f = Vec::with_capacity(64);
        f.extend_from_slice(&first_edge.to_le_bytes());
        f.extend_from_slice(&num_edges.to_le_bytes());
        f.extend_from_slice(&texture.to_le_bytes());
        f.extend_from_slice(&[0u8; 40]); // styles[10]
        f.extend_from_slice(&0i32.to_le_bytes()); // vindex
        f.extend_from_slice(&0i32.to_le_bytes()); // orig_face
        f.extend_from_slice(&0i32.to_le_bytes()); // info
        debug_assert_eq!(f.len(), 64);
        f
    }

    /// Build a 48-byte model lump entry (world spawn style).
    fn model_bytes(mins: [f32; 3], maxs: [f32; 3], origin: [f32; 3]) -> Vec<u8> {
        let mut m = Vec::with_capacity(48);
        for v in [mins, maxs, origin] {
            for c in v {
                m.extend_from_slice(&c.to_le_bytes());
            }
        }
        m.extend_from_slice(&(-1i32).to_le_bytes()); // head_node (no tree)
        m.extend_from_slice(&0i32.to_le_bytes()); // first_face
        m.extend_from_slice(&0i32.to_le_bytes()); // num_faces
        debug_assert_eq!(m.len(), 48);
        m
    }

    /// Build a small but structurally valid BSP v29 buffer:
    /// 4 vertices (a floor quad), 1 plane, 3 surfedges, 1 face (quad),
    /// 1 model (world spawn), and an entities string.
    #[must_use]
    pub fn minimal_bsp() -> Vec<u8> {
        let mut b = BspBuilder::new();

        // Vertices: floor quad corners at z=0.
        b.push_f32s(
            Lump::Vertices,
            &[
                0.0, 0.0, 0.0, 64.0, 0.0, 0.0, 64.0, 64.0, 0.0, 0.0, 64.0, 0.0,
            ],
        );

        // Planes: one floor plane (normal up, dist 0).
        b.push_f32s(Lump::Plans, &[0.0, 0.0, 1.0, 0.0]);

        // Surfedges: two forward edges (0->1, 1->2) + one reversed (2->0).
        b.push_i32s(Lump::SurfaceEdges, &[1, 2, -2]);

        // Faces: one quad using surfedges 0..3, texture 0.
        b.set_lump(Lump::Faces, &face_bytes(0, 3, 0));

        // Models: world spawn with a 64x64x0 bbox.
        b.set_lump(
            Lump::Models,
            &model_bytes([0.0, 0.0, 0.0], [64.0, 64.0, 0.0], [0.0, 0.0, 0.0]),
        );

        // Entities: a minimal key/value blob.
        b.set_lump(Lump::Entities, b"{classname \"worldspawn\"}\0");

        b.build()
    }
}

#[cfg(test)]
mod tests {
    use super::bsp_builder::{BspBuilder, minimal_bsp};
    use super::*;

    #[test]
    fn parses_minimal_bsp_round_trip() {
        let bytes = minimal_bsp();
        let bsp = parse_bsp(&bytes).expect("minimal bsp should parse");

        assert_eq!(bsp.vertex_count(), 4);
        assert_eq!(bsp.plane_count(), 1);
        assert_eq!(bsp.surfedge_count(), 3);
        assert_eq!(bsp.face_count(), 1);
        assert_eq!(bsp.model_count(), 1);

        let v0 = bsp.vertex(0).unwrap();
        assert_eq!((v0.x, v0.y, v0.z), (0.0, 0.0, 0.0));
        let v2 = bsp.vertex(2).unwrap();
        assert_eq!((v2.x, v2.y, v2.z), (64.0, 64.0, 0.0));

        let plane = bsp.plane(0).unwrap();
        assert_eq!(plane.normal, [0.0, 0.0, 1.0]);
        assert_eq!(plane.dist, 0.0);

        let se = bsp.surfedge(2).unwrap();
        assert!(se.is_reversed());
        assert_eq!(se.edge_index(), 2);

        let face = bsp.face(0).unwrap();
        assert_eq!(face.first_edge, 0);
        assert_eq!(face.num_edges, 3);
        assert_eq!(face.texture, 0);

        let model = bsp.model(0).unwrap();
        assert_eq!(model.mins, [0.0, 0.0, 0.0]);
        assert_eq!(model.maxs, [64.0, 64.0, 0.0]);

        assert_eq!(bsp.entities_string(), Some("{classname \"worldspawn\"}"));
    }

    #[test]
    fn rejects_wrong_version() {
        let mut bytes = minimal_bsp();
        bytes[0] = 28; // version 28
        assert_eq!(parse_bsp(&bytes), Err(BspError::BadVersion(28)));
    }

    #[test]
    fn rejects_truncated_header() {
        let bytes = minimal_bsp();
        let err = parse_bsp(&bytes[..64]).unwrap_err();
        assert_eq!(err, BspError::TooShort);
    }

    #[test]
    fn rejects_empty_input() {
        assert_eq!(parse_bsp(&[]), Err(BspError::TooShort));
    }

    #[test]
    fn rejects_out_of_bounds_lump() {
        let mut bytes = minimal_bsp();
        // Corrupt the entities lump offset (entry 0: len at 4, off at 8).
        bytes[8..12].copy_from_slice(&i32::MAX.to_le_bytes());
        let err = parse_bsp(&bytes).unwrap_err();
        assert_eq!(err, BspError::LumpOutOfBounds { lump: "entities" });
    }

    #[test]
    fn rejects_negative_lump_length() {
        let mut bytes = minimal_bsp();
        // Corrupt the vertices lump length (entry 3: len at 4 + 3*8 = 28).
        let off = 4 + 3 * 8;
        bytes[off..off + 4].copy_from_slice(&(-5i32).to_le_bytes());
        let err = parse_bsp(&bytes).unwrap_err();
        assert_eq!(err, BspError::NegativeLumpEntry { lump: "vertices" });
    }

    #[test]
    fn rejects_misaligned_vertices_lump() {
        let mut b = BspBuilder::new();
        // 14 bytes is not a multiple of 12 -> invalid vertex count.
        b.set_lump(Lump::Vertices, &[0u8; 14]);
        let bytes = b.build();
        let err = parse_bsp(&bytes).unwrap_err();
        assert_eq!(err, BspError::TruncatedLump { lump: "vertices" });
    }

    #[test]
    fn rejects_face_referencing_missing_surfedge() {
        let mut b = BspBuilder::new();
        b.push_f32s(Lump::Vertices, &[0.0; 12]); // 1 vertex
        b.push_i32s(Lump::SurfaceEdges, &[0]); // 1 surfedge
        // Face claims 10 edges starting at 0 -> exceeds surfedge count.
        let mut face = Vec::new();
        face.extend_from_slice(&0i32.to_le_bytes());
        face.extend_from_slice(&10i32.to_le_bytes());
        face.extend_from_slice(&[0u8; 56]);
        b.set_lump(Lump::Faces, &face);
        let bytes = b.build();
        let err = parse_bsp(&bytes).unwrap_err();
        assert_eq!(err, BspError::TruncatedLump { lump: "faces" });
    }

    #[test]
    fn builder_round_trips_arbitrary_lumps() {
        let mut b = BspBuilder::new();
        b.push_i32s(Lump::Lights, &[1, 2, 3]);
        b.set_lump(Lump::Textures, b"abc");
        let bytes = b.build();
        let bsp = parse_bsp(&bytes).unwrap();

        let mut expected = Vec::new();
        for v in [1i32, 2, 3] {
            expected.extend_from_slice(&v.to_le_bytes());
        }
        assert_eq!(&bsp.data[Lump::Lights.index()], &expected);
        assert_eq!(&bsp.data[Lump::Textures.index()], b"abc");
    }

    #[test]
    fn parses_face_styles_and_vindex() {
        let mut b = BspBuilder::new();
        b.push_f32s(Lump::Vertices, &[0.0; 12]);
        b.push_i32s(Lump::SurfaceEdges, &[0]);
        let mut face = vec![0u8; 64];
        face[0..4].copy_from_slice(&0i32.to_le_bytes()); // first_edge
        face[4..8].copy_from_slice(&1i32.to_le_bytes()); // num_edges
        face[8..12].copy_from_slice(&2i32.to_le_bytes()); // texture
        face[12..16].copy_from_slice(&7u32.to_le_bytes()); // styles[0]
        face[52..56].copy_from_slice(&9i32.to_le_bytes()); // vindex
        b.set_lump(Lump::Faces, &face);
        let bytes = b.build();

        let bsp = parse_bsp(&bytes).unwrap();
        let f = bsp.face(0).unwrap();
        assert_eq!(f.texture, 2);
        assert_eq!(f.styles[0], 7);
        assert_eq!(f.styles[1], 0);
        assert_eq!(f.vindex, 9);
    }
}
