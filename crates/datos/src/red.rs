//! Descargas con caché en disco: repetir una orden no vuelve a molestar a ningún servidor.
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

pub type Res<T> = Result<T, Box<dyn std::error::Error>>;
const AGENTE: &str = "ccamantares-map/0.1 (+https://github.com/juaquicar/ccamantares)";

pub fn cache(p: &str) -> PathBuf {
    let base = std::env::var("ANTARES_CACHE")
        .unwrap_or_else(|_| format!("{}/.cache/ccamantares", std::env::var("HOME").unwrap_or_else(|_| ".".into())));
    let f = Path::new(&base).join(p);
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    f
}

/// GET (o POST si hay cuerpo), con tres intentos.
pub fn bajar(url: &str, cuerpo: Option<&str>) -> Res<Vec<u8>> {
    let ag = ureq::AgentBuilder::new().timeout(Duration::from_secs(300)).user_agent(AGENTE).build();
    let mut fallo = String::new();
    for n in 0..4u64 {
        std::thread::sleep(Duration::from_millis(300 + n * n * 5000));
        let r = match cuerpo {
            Some(c) => ag.post(url).send_form(&[("data", c)]),
            None => ag.get(url).call(),
        };
        match r {
            Ok(r) => {
                let mut v = Vec::new();
                r.into_reader().read_to_end(&mut v)?;
                return Ok(v);
            }
            Err(e) => fallo = e.to_string(),
        }
    }
    Err(fallo.into())
}

pub fn con_cache(fichero: &str, url: &str, cuerpo: Option<&str>) -> Res<Vec<u8>> {
    let f = cache(fichero);
    if let Ok(b) = std::fs::read(&f) {
        if !b.is_empty() {
            return Ok(b);
        }
    }
    let b = bajar(url, cuerpo)?;
    std::fs::write(&f, &b)?;
    Ok(b)
}

/// Reparte el trabajo entre pocos hilos: rápido, pero sin avasallar.
pub fn en_paralelo<T: Sync>(hilos: usize, l: &[T], f: impl Fn(&T) + Sync) {
    let i = Mutex::new(0);
    std::thread::scope(|s| {
        for _ in 0..hilos {
            s.spawn(|| loop {
                let k = {
                    let mut g = i.lock().unwrap();
                    *g += 1;
                    *g - 1
                };
                let Some(x) = l.get(k) else { break };
                f(x);
            });
        }
    });
}
