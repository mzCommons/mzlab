use super::*;

const SITE: &str = "https://data.example.org/a/b?c=d";

fn env(plain: bool, vars: &[(&str, &str)]) -> Option<Settings> {
    Settings::from_env(plain, |k| {
        vars.iter().find(|v| v.0 == k).map(|v| v.1.to_string())
    })
}

#[test]
fn the_environment_names_the_proxy_and_the_hosts_without_it() {
    let vars = [
        ("HTTPS_PROXY", "http://proxy.lab:8080"),
        ("NO_PROXY", "other.org, .Example.com,10.0.0.7:443"),
    ];
    let s = env(false, &vars).unwrap();
    assert_eq!(s.proxy_for(SITE), Some("http://proxy.lab:8080"));
    for direct in [
        "https://other.org/x",
        "https://a.other.org:8443",
        "https://b.example.com",
        "https://10.0.0.7",
    ] {
        assert_eq!(s.proxy_for(direct), None, "{direct}");
    }
    assert!(s.proxy_for("https://another.org").is_some());
    assert_eq!(env(false, &[("NO_PROXY", "a.org")]), None);
    assert_eq!(env(true, &[("HTTP_PROXY", "http://bad")]), None);
    assert_eq!(env(false, &[("HTTPS_PROXY", "")]).unwrap().proxy, None);
}

#[test]
fn this_computer_is_never_reached_through_a_proxy() {
    let s = env(false, &[("ALL_PROXY", "proxy.lab:8080")]).unwrap();
    for own in [
        "http://127.0.0.1:11434/api",
        "http://localhost:11434",
        "http://[::1]:80/",
    ] {
        assert_eq!(s.proxy_for(own), None, "{own}");
    }
    assert!(s.proxy_for("https://localhost.example.org").is_some());
}

#[test]
fn the_settings_of_windows() {
    let one = Settings::from_windows("proxy.lab:8080", "*.example.com;192.168.*;<local>");
    assert_eq!(one.proxy_for(SITE), Some("proxy.lab:8080"));
    for direct in [
        "https://a.example.com",
        "https://192.168.4.5",
        "https://intranet",
    ] {
        assert_eq!(one.proxy_for(direct), None, "{direct}");
    }
    let each = Settings::from_windows("http=a.lab:1;https=b.lab:2", "");
    assert_eq!(each.proxy_for(SITE), Some("b.lab:2"));
    assert_eq!(Settings::from_windows("socks=a.lab:1", "").proxy, None);
}

#[test]
fn the_settings_of_macos() {
    let text = "<dictionary> {\n  ExceptionsList : <array> {\n    0 : *.local\n    1 : 169.254.*\n  }\n  ExcludeSimpleHostnames : 1\n  HTTPEnable : 0\n  HTTPSEnable : 1\n  HTTPSPort : 3128\n  HTTPSProxy : proxy.lab\n}\n";
    let s = Settings::from_mac(text);
    assert_eq!(s.proxy_for(SITE), Some("proxy.lab:3128"));
    for direct in ["https://nas.local", "https://169.254.1.1", "https://nas"] {
        assert_eq!(s.proxy_for(direct), None, "{direct}");
    }
    let off = text.replace("HTTPSEnable : 1", "HTTPSEnable : 0");
    assert_eq!(Settings::from_mac(&off).proxy, None);
}
