use crate::config::Config;
use crate::logger;
use crate::network;
use serde_json::Value;

const NOTIFICATIONS_URL: &str = "https://rudan177.github.io/OOOInterface/info/info-UA.json";

pub fn fetch_notifications(cfg: &Config) -> Value {
    logger::info(&format!("获取通知: {NOTIFICATIONS_URL}"));
    let proxy = network::get_system_proxy(cfg);
    match network::http_get_text(NOTIFICATIONS_URL, 15, proxy.as_deref()) {
        Ok((status, body)) if (200..300).contains(&status) => match serde_json::from_str::<Value>(&body) {
            Ok(v) => {
                logger::info("通知获取成功");
                format_notifications(&v)
            }
            Err(e) => {
                logger::error(&format!("通知解析失败: {e}"));
                Value::Array(vec![])
            }
        },
        Ok((status, _)) => {
            logger::error(&format!("通知请求失败: HTTP {status}"));
            Value::Array(vec![])
        }
        Err(e) => {
            logger::error(&format!("通知请求失败: {e}"));
            Value::Array(vec![])
        }
    }
}

/// 与 JS 版 formatNotifications 一致：按 key 中的数字倒序。
pub fn format_notifications(raw: &Value) -> Value {
    let Some(obj) = raw.as_object() else {
        return Value::Array(vec![]);
    };
    let mut items: Vec<(i64, Value)> = obj
        .iter()
        .map(|(key, value)| {
            let digits: String = key.chars().filter(|c| c.is_ascii_digit()).collect();
            let sort_key = digits.parse::<i64>().unwrap_or(0);
            let item = if value.is_object() {
                let title = value.get("title").and_then(|v| v.as_str()).unwrap_or("");
                let text = value.get("text").and_then(|v| v.as_str()).unwrap_or("");
                let link = value
                    .get("link")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| Value::String(s.to_string()))
                    .unwrap_or(Value::Null);
                serde_json::json!({
                    "id": key,
                    "sortKey": sort_key,
                    "title": title,
                    "link": link,
                    "text": text
                })
            } else {
                serde_json::json!({
                    "id": key,
                    "sortKey": 0,
                    "title": "",
                    "link": Value::Null,
                    "text": ""
                })
            };
            (if value.is_object() { sort_key } else { 0 }, item)
        })
        .collect();
    items.sort_by(|a, b| b.0.cmp(&a.0));
    Value::Array(items.into_iter().map(|(_, v)| v).collect())
}
