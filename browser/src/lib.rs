//! Optional enhancements. Setup and key management also work with scripts off.
#![forbid(unsafe_code)]
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{HtmlElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

#[wasm_bindgen(start)]
pub fn boot() -> Result<(), JsValue> {
    let Some(window) = web_sys::window() else {
        return Ok(());
    };
    let Some(doc) = window.document() else {
        return Ok(());
    };
    if let Some(form) = doc.query_selector("form.chooser")? {
        bind_picker(form.dyn_into()?, &doc, &window)?;
    }
    if let Some(sel) = doc.get_element_by_id("local-offset") {
        let minutes = -(js_sys::Date::new_0().get_timezone_offset() as i32);
        sel.dyn_into::<HtmlSelectElement>()?
            .set_value(&minutes.to_string());
    }
    if let (Some(wrapper), Some(file), Some(id), Some(secret), Some(status), Some(callback)) = (
        doc.get_element_by_id("import-client"),
        doc.get_element_by_id("client-file"),
        doc.get_element_by_id("client_id"),
        doc.get_element_by_id("client_secret"),
        doc.get_element_by_id("import-status"),
        doc.get_element_by_id("callback"),
    ) {
        let input = file.dyn_into::<HtmlInputElement>()?;
        let client = id.dyn_into::<HtmlInputElement>()?;
        let secret = secret.dyn_into::<HtmlInputElement>()?;
        let callback = callback.dyn_into::<HtmlInputElement>()?.value();
        let picker = input.clone();
        let handler = Closure::<dyn FnMut()>::new(move || {
            let Some(file) = picker.files().and_then(|files| files.get(0)) else {
                return;
            };
            client.set_value("");
            secret.set_value("");
            status.set_text_content(Some(
                "Select a valid Google Web application JSON file for this redirect URI.",
            ));
            if file.size() > 65536. {
                return;
            }
            let (id, secret, status, callback) = (
                client.clone(),
                secret.clone(),
                status.clone(),
                callback.clone(),
            );
            spawn_local(async move {
                let Some(raw) = JsFuture::from(file.text())
                    .await
                    .ok()
                    .and_then(|v| v.as_string())
                else {
                    return;
                };
                if let Some((client_id, client_secret)) = read_web_client(&raw, &callback) {
                    id.set_value(&client_id);
                    secret.set_value(&client_secret);
                    status.set_text_content(Some(
                        "Google client imported. The redirect URI matches this Worker.",
                    ));
                }
            });
        });
        input.add_event_listener_with_callback("change", handler.as_ref().unchecked_ref())?;
        wrapper.remove_attribute("hidden")?;
        handler.forget();
    }
    if let Some(form) = doc.query_selector("#profile-form, #access-form")?
        && let Some(status) = doc.get_element_by_id("profile-status")
    {
        let handler = Closure::<dyn FnMut()>::new(move || {
            status.set_text_content(Some("Unsaved changes"));
        });
        form.add_event_listener_with_callback("input", handler.as_ref().unchecked_ref())?;
        handler.forget();
    }
    if let Some(button) = doc.query_selector("button[data-wait]")?
        && let Some(form) = button.closest("form")?
    {
        let handler = Closure::<dyn FnMut()>::new(move || {
            button.set_text_content(button.get_attribute("data-wait").as_deref());
            let _ = button.set_attribute("disabled", "");
        });
        form.add_event_listener_with_callback("submit", handler.as_ref().unchecked_ref())?;
        handler.forget();
    }
    let clipboard = window.navigator().clipboard();
    if clipboard.is_null() || clipboard.is_undefined() {
        return Ok(());
    }
    let buttons = doc.query_selector_all("button[data-copy]")?;
    for i in 0..buttons.length() {
        let Some(node) = buttons.item(i) else {
            continue;
        };
        let button = node.dyn_into::<HtmlElement>()?;
        let Some(id) = button.get_attribute("data-copy") else {
            continue;
        };
        let Some(el) = doc.get_element_by_id(&id) else {
            continue;
        };
        let secret = id == "key";
        let field = el.dyn_into::<HtmlElement>()?;
        let document = doc.clone();
        let control = button.clone();
        let w = window.clone();
        let handler = Closure::<dyn FnMut()>::new(move || {
            let muse = control.has_attribute("data-muse");
            if muse && control.has_attribute("data-open-only") {
                let _ = w.open_with_url_and_target_and_features(
                    "https://muse.ai/",
                    "_blank",
                    "noopener,noreferrer",
                );
                return;
            }
            let value = if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
                if !muse {
                    input.select();
                }
                input.value()
            } else if let Some(input) = field.dyn_ref::<HtmlTextAreaElement>() {
                input.select();
                input.value()
            } else {
                return;
            };
            let btn = control.clone();
            let task = w.navigator().clipboard().write_text(&value);
            let window = w.clone();
            let doc = document.clone();
            spawn_local(async move {
                let ok = JsFuture::from(task).await.is_ok();
                if ok
                    && !secret
                    && let Ok(Some(other)) = doc.query_selector("button[data-copy=key]")
                {
                    other.set_text_content(Some("Copy API key"));
                }
                btn.set_inner_text(match (ok, muse, secret) {
                    (true, true, _) => "Open Muse",
                    (true, _, true) => "API key copied",
                    (true, _, _) => "Copied",
                    (false, true, _) => "Copy the message below manually",
                    (false, _, _) => "Copy manually",
                });
                if ok
                    && (muse || secret)
                    && let Ok(Some(opener)) = doc.query_selector("button[data-muse]")
                {
                    let _ = opener.set_attribute("data-open-only", "");
                    opener.set_text_content(Some("Open Muse"));
                }
                if ok && muse {
                    let _ = window.open_with_url_and_target_and_features(
                        "https://muse.ai/",
                        "_blank",
                        "noopener,noreferrer",
                    );
                }
            });
        });
        button.add_event_listener_with_callback("click", handler.as_ref().unchecked_ref())?;
        button.remove_attribute("hidden")?;
        handler.forget();
    }
    Ok(())
}

fn bind_picker(
    form: web_sys::HtmlFormElement,
    doc: &web_sys::Document,
    window: &web_sys::Window,
) -> Result<(), JsValue> {
    let chooser = form.clone();
    let warning = doc.get_element_by_id("choose-access");
    if let Some(msg) = warning.clone() {
        let clear = Closure::<dyn FnMut()>::new(move || {
            let _ = msg.set_attribute("hidden", "");
        });
        form.add_event_listener_with_callback("input", clear.as_ref().unchecked_ref())?;
        clear.forget();
    }
    let w = window.clone();
    let submit = Closure::<dyn FnMut(web_sys::SubmitEvent)>::new(move |e: web_sys::SubmitEvent| {
        let Some(button) = e.submitter() else {
            e.prevent_default();
            return;
        };
        if e.default_prevented() || chooser.has_attribute("aria-busy") {
            e.prevent_default();
            return;
        }
        let checked = |selector: &str| chooser.query_selector(selector).ok().flatten().is_some();
        let personal = checked("[name=about]:checked,[name=goals]:checked,[name=body]:checked");
        let health = checked("[name=daily]:checked,[name=baseline]:checked")
            && checked("[name=sleep]:checked,[name=activity]:checked,[name=vitals]:checked");
        if !(personal || health) {
            e.prevent_default();
            if let Some(msg) = &warning {
                let _ = msg.remove_attribute("hidden");
            }
            if let Ok(Some(details)) = chooser.query_selector(".new-access") {
                let _ = details.set_attribute("open", "");
            }
            return;
        }
        let _ = chooser.set_attribute("aria-busy", "true");
        let Some(dest) = button.get_attribute("data-launch") else {
            return;
        };
        let target = w.clone();
        let launch = move || {
            let _ = target.open_with_url_and_target_and_features(
                &dest,
                "_blank",
                "noopener,noreferrer",
            );
        };
        let Some(text) = button.get_attribute("data-setup") else {
            launch();
            return;
        };
        // Never send the user to a chat with stale clipboard contents if copying
        // fails. The response also contains a manual link and setup instructions.
        let clipboard = w.navigator().clipboard();
        if clipboard.is_undefined() || clipboard.is_null() {
            return;
        }
        let Some(kind) = button.get_attribute("value") else {
            return;
        };
        let Ok(Some(selected)) = chooser.query_selector("#chosen-app") else {
            return;
        };
        e.prevent_default();
        let task = clipboard.write_text(&text);
        let form = chooser.clone();
        spawn_local(async move {
            let copied = JsFuture::from(task).await.is_ok();
            // A native submit doesn't serialize a clicked button. Include its kind
            // only while building this POST. Re-entering submit events is unreliable.
            let _ = selected.set_attribute("value", &kind);
            let _ = selected.set_attribute("name", "kind");
            let posted = form.submit().is_ok();
            let _ = selected.remove_attribute("name");
            if posted && copied {
                launch();
            } else if !posted {
                let _ = form.remove_attribute("aria-busy");
            }
        });
    });
    form.add_event_listener_with_callback("submit", submit.as_ref().unchecked_ref())?;
    submit.forget();
    let reset = Closure::<dyn FnMut()>::new(move || {
        let _ = form.remove_attribute("aria-busy");
    });
    window.add_event_listener_with_callback("pageshow", reset.as_ref().unchecked_ref())?;
    reset.forget();
    Ok(())
}

fn read_web_client(raw: &str, callback: &str) -> Option<(String, String)> {
    let data = js_sys::JSON::parse(raw).ok()?;
    let web = js_sys::Reflect::get(&data, &JsValue::from_str("web")).ok()?;
    let prop = |name: &str| js_sys::Reflect::get(&web, &JsValue::from_str(name)).ok();
    let uris = prop("redirect_uris")?.dyn_into::<js_sys::Array>().ok()?;
    if !uris.includes(&JsValue::from_str(callback), 0) {
        return None;
    }
    Some((
        prop("client_id")?.as_string()?,
        prop("client_secret")?.as_string()?,
    ))
}
