//! `antares-datos fichas`    recoge el directorio y escribe web/datos/empresas.json
//! `antares-datos geografia` descarga Catastro, OSM y Natural Earth a la caché
//! `antares-datos mundo`     hornea las teselas de web/datos/
mod fichas;
mod geografia;
mod mundo;
mod red;

fn main() {
    let orden = std::env::args().nth(1).unwrap_or_default();
    let r = match orden.as_str() {
        "fichas" => fichas::ejecutar(),
        "geografia" => geografia::ejecutar(),
        "mundo" => mundo::ejecutar(),
        _ => Err("uso: antares-datos fichas | geografia | mundo".into()),
    };
    if let Err(e) = r {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
