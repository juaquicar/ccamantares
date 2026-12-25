//! Lo justo para manejar la página desde Rust.
use wasm_bindgen::{closure::Closure, convert::FromWasmAbi, JsCast, JsValue};
use web_sys::{Document, Element, EventTarget, HtmlElement, Window};

pub fn ventana() -> Window {
    web_sys::window().expect("window")
}
pub fn doc() -> Document {
    ventana().document().expect("document")
}
pub fn el(id: &str) -> Option<HtmlElement> {
    doc().get_element_by_id(id)?.dyn_into().ok()
}
pub fn pon(id: &str, html: &str) {
    if let Some(e) = el(id) {
        e.set_inner_html(html);
    }
}
pub fn clase(id: &str, c: &str, si: bool) {
    if let Some(e) = el(id) {
        let _ = e.class_list().toggle_with_force(c, si);
    }
}
pub fn atributo(id: &str, k: &str, v: &str) {
    if let Some(e) = el(id) {
        let _ = e.set_attribute(k, v);
    }
}
/// Escucha para siempre: la aplicación dura lo que la página.
pub fn oye<E: FromWasmAbi + 'static>(t: &EventTarget, ev: &str, f: impl FnMut(E) + 'static) {
    let c = Closure::<dyn FnMut(E)>::new(f);
    let o = web_sys::AddEventListenerOptions::new();
    o.set_passive(false);
    o.set_capture(ev == "error");
    let _ = t.add_event_listener_with_callback_and_add_event_listener_options(ev, c.as_ref().unchecked_ref(), &o);
    c.forget();
}
/// El elemento con `data-a` que recibió la pulsación, con su acción y su valor.
pub fn accion(t: Option<EventTarget>) -> Option<(String, String, Element)> {
    let e = t?.dyn_into::<Element>().ok()?.closest("[data-a]").ok()??;
    Some((e.get_attribute("data-a")?, e.get_attribute("data-v").unwrap_or_default(), e))
}
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
pub fn consulta(q: &str) -> bool {
    ventana().match_media(q).ok().flatten().is_some_and(|m| m.matches())
}
pub fn guarda(k: &str, v: &str) {
    if let Ok(Some(s)) = ventana().local_storage() {
        let _ = s.set_item(k, v);
    }
}
pub fn lee(k: &str) -> Option<String> {
    ventana().local_storage().ok()??.get_item(k).ok()?
}
pub async fn baja(url: &str) -> Result<Vec<u8>, JsValue> {
    let r: web_sys::Response = wasm_bindgen_futures::JsFuture::from(ventana().fetch_with_str(url)).await?.dyn_into()?;
    if !r.ok() {
        return Err(JsValue::from_str(&format!("{url}: {}", r.status())));
    }
    let b = wasm_bindgen_futures::JsFuture::from(r.array_buffer()?).await?;
    Ok(js_sys::Uint8Array::new(&b).to_vec())
}
/// Ofrece un texto como fichero descargable.
pub fn descarga(nombre: &str, tipo: &str, texto: &str) -> Result<(), JsValue> {
    let o = web_sys::BlobPropertyBag::new();
    o.set_type(tipo);
    let b = web_sys::Blob::new_with_str_sequence_and_options(&js_sys::Array::of1(&texto.into()), &o)?;
    let u = web_sys::Url::create_object_url_with_blob(&b)?;
    let a: web_sys::HtmlAnchorElement = doc().create_element("a")?.dyn_into()?;
    a.set_href(&u);
    a.set_download(nombre);
    a.click();
    web_sys::Url::revoke_object_url(&u)
}
