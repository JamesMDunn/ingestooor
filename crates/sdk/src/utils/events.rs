use base64::prelude::*;
use regex::Regex;
use solana_transaction_status::option_serializer::OptionSerializer;

// Ripped from https://github.com/coral-xyz/anchor/blob/v0.29.0/ts/packages/anchor/src/program/event.ts#L183

const PROGRAM_LOG: &str = "Program log: ";
const PROGRAM_DATA: &str = "Program data: ";
const PROGRAM_LOG_START_INDEX: usize = PROGRAM_LOG.len();
const PROGRAM_DATA_START_INDEX: usize = PROGRAM_DATA.len();

struct SimpleStack<T> {
    items: Vec<T>,
}

impl<T> SimpleStack<T> {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn push(&mut self, item: T) {
        self.items.push(item);
    }

    pub fn pop(&mut self) -> Option<T> {
        self.items.pop()
    }

    pub fn current(&self) -> Option<&T> {
        self.items.last()
    }

    pub fn length(&self) -> usize {
        self.items.len()
    }
}

pub fn get_program_events_from_logs(
    logs: &OptionSerializer<Vec<String>>,
    program_id: &str,
) -> Vec<Vec<u8>> {
    let OptionSerializer::Some(logs) = logs else {
        return vec![];
    };

    let mut program_stack: SimpleStack<&str> = SimpleStack::new();
    let mut events: Vec<Vec<u8>> = Vec::new();

    for log in logs {
        let handle_log_data = handle_log(&program_stack, log, program_id);
        if let Some(event) = handle_log_data.event {
            events.push(event);
        }
        if let Some(new_program) = handle_log_data.new_program {
            program_stack.push(new_program);
        }
        if handle_log_data.did_pop {
            program_stack.pop();
        }
    }

    events
}

struct HandleLogData<'a> {
    event: Option<Vec<u8>>,
    new_program: Option<&'a str>,
    did_pop: bool,
}

fn handle_log<'a>(stack: &SimpleStack<&str>, log: &str, program_id: &'a str) -> HandleLogData<'a> {
    if stack.length() > 0 && stack.current().unwrap() == &program_id {
        return handle_program_log(log, program_id);
    } else {
        return handle_system_log(log, program_id);
    }
}

fn handle_program_log<'a>(log: &str, program_id: &'a str) -> HandleLogData<'a> {
    let log_str;
    if log.starts_with(PROGRAM_LOG) {
        log_str = &log[PROGRAM_LOG_START_INDEX..];
    } else if log.starts_with(PROGRAM_DATA) {
        log_str = &log[PROGRAM_DATA_START_INDEX..];
    } else {
        return handle_system_log(log, program_id); // handle_system_log stuff
    }

    let event = BASE64_STANDARD.decode(log_str).ok();

    HandleLogData {
        event,
        new_program: None,
        did_pop: false,
    }
}

fn handle_system_log<'a>(log: &str, program_id: &'a str) -> HandleLogData<'a> {
    let log_start = log.split(':').next().unwrap();
    let success_regex = Regex::new(r"Program (.*) success").unwrap();

    if success_regex.is_match(log_start) {
        HandleLogData {
            event: None,
            new_program: None,
            did_pop: true,
        }
    } else if log_start.starts_with(&format!("Program {program_id} invoke")) {
        HandleLogData {
            event: None,
            new_program: Some(program_id),
            did_pop: false,
        }
    } else if log_start.contains("invoke") {
        HandleLogData {
            event: None,
            new_program: Some("cpi"), // Any string, doesn't matter
            did_pop: false,
        }
    } else {
        HandleLogData {
            event: None,
            new_program: None,
            did_pop: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Result;

    #[test]
    fn check_program_event_parsing() -> Result<()> {
        let logs: Vec<String> = vec![
          "Program ComputeBudget111111111111111111111111111111 invoke [1]".into(),
          "Program ComputeBudget111111111111111111111111111111 success".into(),
          "Program ComputeBudget111111111111111111111111111111 invoke [1]".into(),
          "Program ComputeBudget111111111111111111111111111111 success".into(),
          "Program Stk5NCWomVN3itaFjLu382u9ibb5jMSHEsh6CuhaGjB invoke [1]".into(),
          "Program log: Instruction: Stake".into(),
          "Program TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA invoke [2]".into(),
          "Program log: Instruction: MintTo".into(),
          "Program TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA consumed 4500 of 166221 compute units".into(),
          "Program TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA success".into(),
          "Program TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA invoke [2]".into(),
          "Program log: Instruction: Transfer".into(),
          "Program TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA consumed 4645 of 158848 compute units".into(),
          "Program TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA success".into(),
          "Program data: mFK8y42ZJnWvpYxMAAAAABIAAAAxLjI4NDI4NTg3MTMxMjk2NDavpYxMAAAAABIAAAAxLjI4NDI4NTg3MTMxMjk2NDg=".into(),
          "Program Stk5NCWomVN3itaFjLu382u9ibb5jMSHEsh6CuhaGjB consumed 52030 of 199700 compute units".into(),
          "Program Stk5NCWomVN3itaFjLu382u9ibb5jMSHEsh6CuhaGjB success".into()
        ];

        let program_id: &str = "Stk5NCWomVN3itaFjLu382u9ibb5jMSHEsh6CuhaGjB";

        let event_bytes = BASE64_STANDARD.decode("mFK8y42ZJnWvpYxMAAAAABIAAAAxLjI4NDI4NTg3MTMxMjk2NDavpYxMAAAAABIAAAAxLjI4NDI4NTg3MTMxMjk2NDg=")?;

        let events =
            get_program_events_from_logs(&OptionSerializer::Some(logs.clone()), program_id);
        assert_eq!(events.len(), 1, "Should only be one event");
        assert_eq!(events[0], event_bytes, "Event bytes should match");

        // token program should not emit any events
        let no_events = get_program_events_from_logs(
            &OptionSerializer::Some(logs.clone()),
            "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA",
        );
        assert_eq!(
            no_events.len(),
            0,
            "Token program should not emit any events"
        );

        Ok(())
    }
}
