//! Proyección del mapa: Mercator en metros, con escala exacta en Sevilla y origen junto a la Giralda.
use std::f64::consts::PI;

pub const LAT0: f64 = 37.3862;
pub const LON0: f64 = -5.9945;
const R: f64 = 6_378_137.0;

fn k0() -> f64 {
    LAT0.to_radians().cos()
}
fn merc(lat: f64) -> f64 {
    (PI / 4.0 + lat.to_radians() / 2.0).tan().ln()
}

/// (lat, lon) → metros (este, norte).
pub fn a_mundo(lat: f64, lon: f64) -> (f64, f64) {
    (R * k0() * (lon - LON0).to_radians(), R * k0() * (merc(lat) - merc(LAT0)))
}

pub fn a_latlon(x: f64, y: f64) -> (f64, f64) {
    let m = y / (R * k0()) + merc(LAT0);
    ((2.0 * m.exp().atan() - PI / 2.0).to_degrees(), LON0 + (x / (R * k0())).to_degrees())
}

/// Distancia en metros sobre la esfera.
pub fn distancia(la1: f64, lo1: f64, la2: f64, lo2: f64) -> f64 {
    let (p1, p2) = (la1.to_radians(), la2.to_radians());
    let a = ((p2 - p1) / 2.0).sin().powi(2) + p1.cos() * p2.cos() * ((lo2 - lo1).to_radians() / 2.0).sin().powi(2);
    2.0 * 6_371_008.8 * a.sqrt().asin()
}

pub fn legible(m: f64) -> String {
    if m < 950.0 {
        format!("{} m", (m / 10.0).round() as i64 * 10)
    } else if m < 20_000.0 {
        format!("{:.1} km", m / 1000.0).replace('.', ",")
    } else {
        format!("{} km", (m / 1000.0).round() as i64)
    }
}

/// UTM (ETRS89) → (lat, lon). Serie de Krüger; error por debajo del milímetro dentro del huso.
pub fn utm_a_latlon(huso: u32, e: f64, n: f64) -> (f64, f64) {
    let f: f64 = 1.0 / 298.257_222_101;
    let k = f / (2.0 - f);
    let a = R / (1.0 + k) * (1.0 + k * k / 4.0 + k.powi(4) / 64.0);
    let b = [
        k / 2.0 - 2.0 * k * k / 3.0 + 37.0 * k.powi(3) / 96.0,
        k * k / 48.0 + k.powi(3) / 15.0,
        17.0 * k.powi(3) / 480.0,
    ];
    let d = [
        2.0 * k - 2.0 * k * k / 3.0 - 2.0 * k.powi(3),
        7.0 * k * k / 3.0 - 8.0 * k.powi(3) / 5.0,
        56.0 * k.powi(3) / 15.0,
    ];
    let (xi, et) = (n / (0.9996 * a), (e - 500_000.0) / (0.9996 * a));
    let (mut x, mut y) = (xi, et);
    for (j, bj) in b.iter().enumerate() {
        let m = 2.0 * (j as f64 + 1.0);
        x -= bj * (m * xi).sin() * (m * et).cosh();
        y -= bj * (m * xi).cos() * (m * et).sinh();
    }
    let chi = (x.sin() / y.cosh()).asin();
    let mut lat = chi;
    for (j, dj) in d.iter().enumerate() {
        lat += dj * (2.0 * (j as f64 + 1.0) * chi).sin();
    }
    let lon = (y.sinh() / x.cos()).atan() + ((huso as f64) * 6.0 - 183.0).to_radians();
    (lat.to_degrees(), lon.to_degrees())
}

/// (lat, lon) → UTM, por Newton sobre la inversa: solo hace falta para pedir recuadros.
pub fn latlon_a_utm(huso: u32, lat: f64, lon: f64) -> (f64, f64) {
    let (mut e, mut n) = (500_000.0, lat * 110_600.0);
    for _ in 0..12 {
        let (a, o) = utm_a_latlon(huso, e, n);
        n += (lat - a) * 111_000.0;
        e += (lon - o) * 111_320.0 * lat.to_radians().cos();
    }
    (e, n)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ida_y_vuelta() {
        for (la, lo) in [(37.39, -5.99), (43.3, -8.4), (28.1, -15.4)] {
            let (x, y) = a_mundo(la, lo);
            let (a, o) = a_latlon(x, y);
            assert!((a - la).abs() < 1e-9 && (o - lo).abs() < 1e-9);
        }
    }
    #[test]
    fn utm() {
        // Puerta del Sol (40.4169, -3.7035) en ETRS89 / UTM 30N: 440316 E, 4474257 N (±30 m)
        let (e, n) = latlon_a_utm(30, 40.4169, -3.7035);
        assert!((e - 440_316.0).abs() < 60.0 && (n - 4_474_257.0).abs() < 60.0, "{e} {n}");
        let (a, o) = utm_a_latlon(30, e, n);
        assert!((a - 40.4169).abs() < 1e-7 && (o + 3.7035).abs() < 1e-7);
    }
    #[test]
    fn sevilla_madrid() {
        let d = distancia(37.389, -5.984, 40.4168, -3.7038);
        assert!((d - 391_000.0).abs() < 3000.0, "{d}");
        assert_eq!(legible(1234.0), "1,2 km");
        assert_eq!(legible(333.0), "330 m");
    }
}
