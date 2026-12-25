//! Tres luces para la misma ciudad.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tema {
    Noche,
    Tarde,
    Dia,
}
pub struct Luz {
    pub colores: [(&'static str, u32); 18],
    pub sol: [f32; 3],
    pub fuerza: f32,
    pub ambiente: f32,
    pub noche: f32,
    pub flor: f32,
    pub expo: f32,
    pub trafico: f32,
}
const NOCHE: Luz = Luz {
    colores: [
        ("u_c_horizonte", 0x222c66), ("u_c_cielo", 0x070b28), ("u_c_sol", 0xa3b2f0), ("u_c_amb", 0x98a4d8),
        ("u_c_agua", 0x0a1c4a), ("u_c_verde", 0x0d2433), ("u_c_tierra", 0x0d1231), ("u_c_vecino", 0x090d26),
        ("u_c_mar", 0x050818), ("u_c_marca", 0x7a1130), ("u_c_via", 0x6a5a5c), ("u_c_via2", 0x252d5c),
        ("u_c_muro", 0x4d5a94), ("u_c_muro2", 0x3a4680), ("u_c_teja", 0x5c5a78), ("u_c_azotea", 0x4a4e6c),
        ("u_c_cristal", 0x0d1233), ("u_c_linea", 0x5d74d8),
    ],
    sol: [-0.45, 0.35, 0.82],
    fuerza: 0.55,
    ambiente: 0.85,
    noche: 1.0,
    flor: 0.62,
    expo: 1.25,
    trafico: 1.0,
};
const TARDE: Luz = Luz {
    colores: [
        ("u_c_horizonte", 0xf0a078), ("u_c_cielo", 0x5a6fb4), ("u_c_sol", 0xffb070), ("u_c_amb", 0xa9a0d0),
        ("u_c_agua", 0x7b7fa8), ("u_c_verde", 0x6d7a55), ("u_c_tierra", 0xa58a80), ("u_c_vecino", 0x8b7a7c),
        ("u_c_mar", 0x5f6c9c), ("u_c_marca", 0xe0523f), ("u_c_via", 0xd9b79c), ("u_c_via2", 0xb59c94),
        ("u_c_muro", 0xf2dcc4), ("u_c_muro2", 0xe6bd92), ("u_c_teja", 0xc0724e), ("u_c_azotea", 0xc9ab97),
        ("u_c_cristal", 0x5b5a7c), ("u_c_linea", 0xffe0c8),
    ],
    sol: [-0.86, 0.12, 0.34],
    fuerza: 1.5,
    ambiente: 0.55,
    noche: 0.45,
    flor: 0.42,
    expo: 0.95,
    trafico: 0.6,
};
const DIA: Luz = Luz {
    colores: [
        ("u_c_horizonte", 0xd5e4f3), ("u_c_cielo", 0x6ea6e6), ("u_c_sol", 0xfff1d8), ("u_c_amb", 0xc3d5f0),
        ("u_c_agua", 0x86b4d8), ("u_c_verde", 0xa9c48c), ("u_c_tierra", 0xe3ddd0), ("u_c_vecino", 0xd3d3cf),
        ("u_c_mar", 0xa5c6e2), ("u_c_marca", 0xf07a68), ("u_c_via", 0xffffff), ("u_c_via2", 0xf3efe6),
        ("u_c_muro", 0xfaf5ea), ("u_c_muro2", 0xf0d9a8), ("u_c_teja", 0xcf8a63), ("u_c_azotea", 0xdcd3c6),
        ("u_c_cristal", 0x6d8dac), ("u_c_linea", 0x8a93b8),
    ],
    sol: [-0.45, -0.52, 0.72],
    fuerza: 0.95,
    ambiente: 0.52,
    noche: 0.0,
    flor: 0.12,
    expo: 0.82,
    trafico: 0.0,
};
impl Tema {
    pub fn luz(self) -> &'static Luz {
        match self {
            Tema::Noche => &NOCHE,
            Tema::Tarde => &TARDE,
            Tema::Dia => &DIA,
        }
    }
    pub fn nombre(self) -> &'static str {
        ["noche", "tarde", "dia"][self as usize]
    }
    pub fn siguiente(self) -> Tema {
        [Tema::Tarde, Tema::Dia, Tema::Noche][self as usize]
    }
    pub fn de(s: &str) -> Tema {
        match s {
            "tarde" => Tema::Tarde,
            "dia" => Tema::Dia,
            _ => Tema::Noche,
        }
    }
}
pub fn lineal(c: u32) -> [f32; 3] {
    [16, 8, 0].map(|d| (((c >> d) & 255) as f32 / 255.0).powf(2.2))
}
/// Las nueve familias de actividad. El rojo queda reservado para el Club y la selección.
pub const FAMILIA: [u32; 9] = [0x7189ff, 0x25d5ff, 0xffb02e, 0xff7a45, 0xff5fa8, 0xffe45c, 0x4fe39a, 0xc77dff, 0xb6f03c];
