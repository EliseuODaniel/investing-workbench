use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use serde_json::{json, Value};

#[test]
fn iwb_mcp_stdio_subprocess_roundtrip() {
    let bin = env!("CARGO_BIN_EXE_iwb");
    let tmp_db = std::env::temp_dir().join(format!(
        "iwb_mcp_e2e_{}.sqlite3",
        uuid::Uuid::new_v4().simple()
    ));

    let mut child = Command::new(bin)
        .args(["--db-path", tmp_db.to_str().expect("utf8 path"), "mcp"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn iwb mcp");

    let mut stdin = child.stdin.take().expect("stdin");
    let stdout = child.stdout.take().expect("stdout");
    let mut reader = BufReader::new(stdout);

    let requests = [
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": { "name": "iwb-e2e-test", "version": "1.0" }
            }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list"
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "iwb.search_investments",
                "arguments": { "query": "BOVA11", "limit": 5 }
            }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "resources/read",
            "params": {
                "uri": "iwb://docs/simulation-validation"
            }
        }),
    ];

    let mut responses: Vec<Value> = Vec::new();
    for req in &requests {
        writeln!(stdin, "{req}").expect("write json-rpc line");
        stdin.flush().expect("flush");
        let mut line = String::new();
        reader.read_line(&mut line).expect("read json-rpc response");
        let parsed: Value = serde_json::from_str(line.trim()).expect("valid json-rpc response");
        responses.push(parsed);
    }

    drop(stdin);
    let status = child.wait().expect("wait child");
    assert!(status.success(), "iwb mcp exited with {status}");

    // Clean up temp SQLite files
    let _ = std::fs::remove_file(&tmp_db);
    let _ = std::fs::remove_file(format!("{}-wal", tmp_db.display()));
    let _ = std::fs::remove_file(format!("{}-shm", tmp_db.display()));

    // 1. initialize
    assert_eq!(responses[0]["id"], 1);
    assert_eq!(
        responses[0]["result"]["serverInfo"]["name"],
        "investing-workbench"
    );

    // 2. tools/list -> 10 tools
    assert_eq!(responses[1]["id"], 2);
    let tools = responses[1]["result"]["tools"]
        .as_array()
        .expect("tools array");
    assert_eq!(tools.len(), 10);

    // 3. tools/call iwb.search_investments
    assert_eq!(responses[2]["id"], 3);
    assert_eq!(responses[2]["result"]["isError"], false);
    let structured = &responses[2]["result"]["structuredContent"];
    assert!(structured["instruments_count"].as_u64().unwrap_or(0) >= 1);

    // 4. resources/read iwb://docs/simulation-validation
    assert_eq!(responses[3]["id"], 4);
    let text = responses[3]["result"]["contents"][0]["text"]
        .as_str()
        .expect("doc text");
    assert!(!text.trim().is_empty());
}
