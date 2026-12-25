//! Constelación Antares: el directorio del Club Cámara Antares sobre una Sevilla en 3D.
pub mod camara;
pub mod malla;
pub mod motor;
pub mod sombreadores;
pub mod tema;

#[cfg(target_arch = "wasm32")]
mod app;
#[cfg(target_arch = "wasm32")]
mod dom;
#[cfg(target_arch = "wasm32")]
mod entrada;
#[cfg(target_arch = "wasm32")]
mod interfaz;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn arranca() {
    console_error_panic_hook::set_once();
    wasm_bindgen_futures::spawn_local(async {
        if let Err(e) = app::arrancar().await {
            web_sys::Element::set_inner_html(
                &dom::el("portada").expect("portada"),
                &format!("<div class=\"fallo\"><h1>No se ha podido abrir el mapa</h1><p>{}</p><p><a href=\"https://camaradesevilla.com/club-camara-antares/empresas-adheridas/\">Ver el directorio en la web de la Cámara</a></p></div>", dom::esc(&e)),
            );
        }
    });
}
