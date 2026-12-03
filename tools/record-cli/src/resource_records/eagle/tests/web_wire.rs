use super::*;

#[test]
fn card_display_uses_builtin_web_routes_and_distinguishes_native_response_envelopes() {
    let addr: SocketAddr = "127.0.0.1:41595".parse().unwrap();
    let info = wire_request(Tool::WebLibrary, json!({})).unwrap();
    assert_eq!(
        (
            info.address,
            info.method,
            info.path.as_str(),
            info.body.as_str()
        ),
        (addr, "GET", "/api/v2/library/info", "")
    );
    let get = wire_request(Tool::WebCard, json!({"id":"CARD-1"})).unwrap();
    assert_eq!(
        (
            get.address,
            get.method,
            get.path.as_str(),
            get.body.as_str()
        ),
        (addr, "GET", "/api/v2/item/get?id=CARD-1", "")
    );
    let update = wire_request(
        Tool::WebUpdate,
        json!({"id":"CARD-1","name":"新标题","annotation":"两版","folders":["keep"]}),
    )
    .unwrap();
    assert_eq!(
        (update.address, update.method, update.path.as_str()),
        (addr, "POST", "/api/v2/item/update")
    );
    assert_eq!(
        serde_json::from_str::<Value>(&update.body).unwrap(),
        json!({"id":"CARD-1","name":"新标题","annotation":"两版"})
    );
    let rename = wire_request(Tool::WebUpdate, json!({"id":"CARD-1","name":"新标题"})).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&rename.body).unwrap(),
        json!({"id":"CARD-1","name":"新标题"})
    );
    let item = json!({"id":"CARD-1","name":"新标题"});
    assert_eq!(
        response_data(Tool::WebCard, 200, json!({"status":"success","data":item})).unwrap(),
        item
    );
    assert!(response_data(Tool::WebCard, 200, json!({"success":true,"data":item})).is_err());
    assert!(response_data(Tool::WebUpdate, 200, json!({"status":"success"})).is_ok());
    let body = r#"{"status":"error","message":"not found"}"#;
    let reply = format!(
        "HTTP/1.1 404 Not Found\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let (status, envelope) = read_response(reply.as_bytes(), true).unwrap();
    assert!(matches!(
        response_data(Tool::WebUpdate, status, envelope),
        Err(CallError::Rejected(_))
    ));
    assert!(read_response(&reply.as_bytes()[..reply.len() - 1], true).is_err());
    assert!(matches!(
        response_data(
            Tool::WebUpdate,
            200,
            json!({"status":"error","message":"not found"})
        ),
        Err(CallError::Rejected(_))
    ));
    for envelope in [json!({"status":"error"}), json!({"status":"other"})] {
        assert!(matches!(
            response_data(Tool::WebUpdate, 200, envelope),
            Err(CallError::Unconfirmed(_))
        ));
    }
    assert!(matches!(
        response_data(Tool::WebUpdate, 500, json!({"status":"success"})),
        Err(CallError::Unconfirmed(_))
    ));
}
