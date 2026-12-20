pub(in crate::project) fn user_key(title: &str) -> String {
    format!("user:{title}")
}

pub(in crate::project) fn plugin_key(plugin: &str, key: &str) -> String {
    format!("plugin:{plugin}:{key}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_keep_plugins_and_the_user_apart() {
        assert_eq!(user_key("Release"), "user:Release");
        assert_eq!(
            plugin_key("flux.yandex", "TRACK-142"),
            "plugin:flux.yandex:TRACK-142"
        );
        assert_ne!(plugin_key("a.b", "c"), plugin_key("a", "b:c"));
    }
}
