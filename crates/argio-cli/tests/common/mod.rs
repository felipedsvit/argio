//! Um assistente que fala MCP com o executável real, com mensagens escritas à mão.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

/// Um assistente conectado.
pub struct Client {
    pub process: Child,
    pub input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    next: u64,
    pub instructions: String,
}

impl Client {
    /// Inicia o servidor e se apresenta como "teste".
    pub fn start(mut command: Command) -> Self {
        let mut process = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let input = process.stdin.take();
        let output = BufReader::new(process.stdout.take().unwrap());
        let mut client = Self { process, input, output, next: 0, instructions: String::new() };
        let started = client.request(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "teste", "version": "0" },
            }),
        );
        client.instructions = started["instructions"].as_str().unwrap().to_owned();
        assert_eq!(started["serverInfo"]["name"], "argio");
        client.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        client
    }

    pub fn send(&mut self, message: &Value) {
        writeln!(self.input.as_mut().unwrap(), "{message}").unwrap();
    }

    pub fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = self.next;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        self.receive(id)
    }

    /// Espera o resultado de um pedido já enviado.
    pub fn receive(&mut self, id: u64) -> Value {
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(answer["id"], id, "a saída só pode ter mensagens do protocolo: {line}");
        answer["result"].clone()
    }

    /// Resultado de uma ferramenta e se ela foi recusada.
    pub fn call(&mut self, tool: &str, arguments: Value) -> (bool, Value) {
        let result = self.request("tools/call", json!({ "name": tool, "arguments": arguments }));
        (result["isError"] == true, result["structuredContent"].clone())
    }

    pub fn ok(&mut self, tool: &str, arguments: Value) -> Value {
        let (refused, result) = self.call(tool, arguments);
        assert!(!refused, "{tool}: {result}");
        result
    }

    pub fn refusal(&mut self, tool: &str, arguments: Value) -> String {
        let (refused, result) = self.call(tool, arguments);
        assert!(refused, "{tool}: {result}");
        result["error"]["code"].as_str().unwrap().to_owned()
    }

    pub fn tools(&mut self) -> Vec<String> {
        let tools = self.request("tools/list", json!({}))["tools"].clone();
        let name = |tool: &Value| tool["name"].as_str().unwrap().to_owned();
        tools.as_array().unwrap().iter().map(name).collect()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // Fechar a entrada encerra o servidor.
        drop(self.input.take());
        drop(self.process.wait());
    }
}
