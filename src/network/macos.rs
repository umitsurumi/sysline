use super::physical_candidate;
use core_foundation::{
    array::CFArray,
    base::{CFType, TCFType},
    dictionary::CFDictionary,
    string::CFString,
};
use system_configuration::dynamic_store::{SCDynamicStore, SCDynamicStoreBuilder};

type Dictionary = CFDictionary<CFString, CFType>;

pub fn primary(available: &[&str]) -> Option<String> {
    let store = SCDynamicStoreBuilder::new("sysline").build()?;
    for protocol in ["IPv4", "IPv6"] {
        if let Some(global) = dictionary(&store, &format!("State:/Network/Global/{protocol}"))
            && let Some(name) = string(&global, "PrimaryInterface")
            && super::physical_candidate(&name, available)
        {
            return Some(name);
        }
        let Some(setup) = dictionary(&store, &format!("Setup:/Network/Global/{protocol}")) else {
            continue;
        };
        let Some(order) = setup
            .find(CFString::new("ServiceOrder"))
            .and_then(|value| value.downcast::<CFArray>())
        else {
            continue;
        };
        for service in order.iter() {
            // SAFETY: property-list arrays contain non-null CF objects; retaining
            // the item keeps it valid independently of the borrowed array entry.
            let service = unsafe { CFType::wrap_under_get_rule(*service) };
            let Some(service) = service.downcast::<CFString>() else {
                continue;
            };
            let Some(state) = dictionary(
                &store,
                &format!("State:/Network/Service/{service}/{protocol}"),
            ) else {
                continue;
            };
            if state.find(CFString::new("Router")).is_some()
                && let Some(name) = string(&state, "InterfaceName")
                && physical_candidate(&name, available)
            {
                return Some(name);
            }
        }
    }
    None
}

fn dictionary(store: &SCDynamicStore, key: &str) -> Option<Dictionary> {
    let dictionary = store.get(key)?.downcast::<CFDictionary>()?;
    // SAFETY: property-list dictionaries have CFString keys and CF object values.
    Some(unsafe { Dictionary::wrap_under_get_rule(dictionary.as_concrete_TypeRef()) })
}

fn string(dictionary: &Dictionary, key: &str) -> Option<String> {
    dictionary
        .find(CFString::new(key))?
        .downcast::<CFString>()
        .map(|value| value.to_string())
}
