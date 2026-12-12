//! The tool loop against a scripted provider and a fake backend: no network, no key.
//! A fixed set of player questions with the tool calls the model makes and what the
//! backend must see (issue #66: limits, the second trade search refused, unknown tools,
//! tool errors passed back).

use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use domain::{
    Admission, BoxFuture, BuildProfile, CharacterProgress, ItemRef, Price, PricedItem, ToolBackend,
    ToolCall, ToolError, ToolOutput, TurnLimits,
};
use serde_json::{Value, json};

use super::*;

type Seen = (Vec<Message>, bool);

/// Replays one response per request and records what each request carried.
struct Scripted {
    responses: Mutex<Vec<Result<Response, ProviderError>>>,
    seen: Mutex<Vec<Seen>>,
}

impl Scripted {
    fn new(mut responses: Vec<Result<Response, ProviderError>>) -> Self {
        responses.reverse();
        Self {
            responses: Mutex::new(responses),
            seen: Mutex::new(Vec::new()),
        }
    }

    fn requests(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

impl LlmProvider for Scripted {
    fn complete<'a>(
        &'a self,
        request: Request<'a>,
        on_text: &'a mut (dyn FnMut(&str) + Send),
        _cancel: &'a AtomicBool,
    ) -> BoxFuture<'a, Result<Response, ProviderError>> {
        self.seen
            .lock()
            .unwrap()
            .push((request.messages.to_vec(), request.tools_allowed));
        let next = self
            .responses
            .lock()
            .unwrap()
            .pop()
            .unwrap_or_else(|| Ok(answer("(script ended)")));
        if let Ok(response) = &next {
            for block in &response.content {
                if let Block::Text(t) = block {
                    on_text(t);
                }
            }
        }
        Box::pin(async move { next })
    }
}

fn answer(text: &str) -> Response {
    Response {
        content: vec![Block::Text(text.into())],
        stop: StopReason::EndTurn,
        usage: Usage {
            input_tokens: 10,
            output_tokens: 5,
            ..Usage::default()
        },
    }
}

fn tool_calls(calls: &[(&str, Value)]) -> Response {
    Response {
        content: calls
            .iter()
            .enumerate()
            .map(|(i, (name, input))| Block::ToolUse {
                id: format!("toolu_{i}"),
                name: (*name).to_string(),
                input: input.clone(),
            })
            .collect(),
        stop: StopReason::ToolUse,
        usage: Usage::default(),
    }
}

/// Records each call with whether it got a trade or progress permit. Rare items need the
/// trade permit, like the shell's backend.
#[derive(Default)]
struct FakeBackend {
    calls: Mutex<Vec<(ToolCall, bool, bool)>>,
    no_build: bool,
}

fn price(origin: PriceOrigin) -> Price {
    Price {
        origin,
        league: Some("Standard".into()),
        value: 3.0,
        unit: "Exalted Orb".into(),
        low: None,
        high: None,
        base_value: Some(3.0),
        listings: Some(12),
        url: None,
    }
}

impl ToolBackend for FakeBackend {
    fn call<'a>(
        &'a self,
        call: &'a ToolCall,
        admission: Admission,
    ) -> BoxFuture<'a, Result<ToolOutput, ToolError>> {
        let trade = admission.trade.is_some();
        let progress = admission.progress;
        self.calls
            .lock()
            .unwrap()
            .push((call.clone(), trade, progress.is_some()));
        let result = match call {
            _ if self.no_build && call.name() != ToolName::PriceItem => Err(ToolError::NoBuild),
            ToolCall::PriceItem {
                item: ItemRef::LastChecked,
            } => Err(ToolError::NoItem),
            ToolCall::PriceItem { .. } if !trade => Err(ToolError::TradeNotAllowed),
            ToolCall::PriceItem { .. } => Ok(ToolOutput::PriceItem(PricedItem {
                name: "Doom Shell".into(),
                base_type: "Vaal Cuirass".into(),
                item_class: Some("Body Armours".into()),
                rarity: "rare".into(),
                price: Some(price(PriceOrigin::Trade)),
                note: None,
            })),
            ToolCall::BuildSummary {} => Ok(ToolOutput::BuildSummary {
                profile: BuildProfile::default(),
                progress: progress.map(|p| {
                    p.share(&CharacterProgress {
                        class: Some("Invoker".into()),
                        level: Some(41),
                        area: Some("The Grelwood".into()),
                        area_level: Some(12),
                        ..CharacterProgress::default()
                    })
                }),
            }),
            ToolCall::BuildCost {} => Ok(ToolOutput::BuildCost(None)),
            _ => Err(ToolError::Failed {
                message: "not available yet".into(),
            }),
        };
        Box::pin(async move { result })
    }
}

impl FakeBackend {
    fn seen(&self) -> Vec<(ToolCall, bool, bool)> {
        self.calls.lock().unwrap().clone()
    }
}

fn config(limits: TurnLimits) -> TurnConfig<'static> {
    TurnConfig {
        model: "test-model",
        max_tokens: 1000,
        limits,
    }
}

struct Run {
    outcome: Result<TurnOutcome, AgentError>,
    events: Vec<AgentEvent>,
    conversation: Conversation,
}

async fn run(
    provider: &Scripted,
    backend: &FakeBackend,
    question: &str,
    limits: TurnLimits,
) -> Run {
    let mut conversation = Conversation::default();
    let mut events = Vec::new();
    let mut sink = |e: AgentEvent| events.push(e);
    let cancel = AtomicBool::new(false);
    let outcome = run_turn(
        provider,
        backend,
        &mut conversation,
        question,
        config(limits),
        &mut sink,
        &cancel,
    )
    .await;
    Run {
        outcome,
        events,
        conversation,
    }
}

/// The tool results in a message: (content JSON, is_error).
fn results_of(message: &Message) -> Vec<(Value, bool)> {
    message
        .content
        .iter()
        .filter_map(|b| match b {
            Block::ToolResult {
                content, is_error, ..
            } => Some((serde_json::from_str(content).unwrap(), *is_error)),
            _ => None,
        })
        .collect()
}

fn trade_on() -> TurnLimits {
    TurnLimits::from_settings(true, true)
}

#[tokio::test]
async fn fixed_questions_make_the_expected_calls() {
    // (question, the calls the model makes, the calls the backend must see)
    type Case = (&'static str, Vec<(&'static str, Value)>, Vec<ToolCall>);
    let cases: Vec<Case> = vec![
        (
            "What's the cheapest upgrade for my body armour?",
            vec![(
                "suggest_upgrades",
                json!({"slot": "Body Armour", "limit": 3}),
            )],
            vec![ToolCall::SuggestUpgrades {
                slot: Some("Body Armour".into()),
                budget_divines: None,
                limit: Some(3),
            }],
        ),
        (
            "How much is my build worth?",
            vec![("build_cost", json!({}))],
            vec![ToolCall::BuildCost {}],
        ),
        (
            "Price my chest piece",
            vec![(
                "price_item",
                json!({"item": {"kind": "slot", "slot": "Body Armour"}}),
            )],
            vec![ToolCall::PriceItem {
                item: ItemRef::Slot {
                    slot: "Body Armour".into(),
                },
            }],
        ),
        (
            "What should I do next at level 30?",
            vec![("guide_next_steps", json!({"level": 30, "count": 3}))],
            vec![ToolCall::GuideNextSteps {
                level: Some(30),
                count: Some(3),
            }],
        ),
    ];
    for (question, calls, expected) in cases {
        let provider = Scripted::new(vec![Ok(tool_calls(&calls)), Ok(answer("done"))]);
        let backend = FakeBackend::default();
        let run = run(&provider, &backend, question, trade_on()).await;
        let outcome = run.outcome.unwrap();
        assert_eq!(outcome.text, "done", "{question}");
        assert_eq!(outcome.requests, 2, "{question}");
        let seen: Vec<ToolCall> = backend.seen().into_iter().map(|(c, _, _)| c).collect();
        assert_eq!(seen, expected, "{question}");
        // The question, the tool round (call + result), then the answer.
        let messages = run.conversation.messages();
        assert_eq!(messages.len(), 4, "{question}");
        assert_eq!(messages[0].text(), question);
    }
}

#[tokio::test]
async fn second_trade_search_in_one_message_is_refused() {
    let both = [
        (
            "price_item",
            json!({"item": {"kind": "slot", "slot": "Body Armour"}}),
        ),
        (
            "price_item",
            json!({"item": {"kind": "slot", "slot": "Helmet"}}),
        ),
    ];
    let provider = Scripted::new(vec![Ok(tool_calls(&both)), Ok(answer("one priced"))]);
    let backend = FakeBackend::default();
    let run = run(&provider, &backend, "price my chest and helmet", trade_on()).await;
    run.outcome.unwrap();
    let permits: Vec<bool> = backend.seen().into_iter().map(|(_, t, _)| t).collect();
    assert_eq!(
        permits,
        [true, false],
        "only the first price_item gets the permit"
    );
    let results = results_of(&run.conversation.messages()[2]);
    assert!(!results[0].1);
    assert_eq!(results[0].0["result"]["price"]["origin"], "trade");
    assert!(results[1].1);
    assert_eq!(results[1].0["error"], "trade_not_allowed");
    // The UI hears both, with the origin of the priced one.
    let tools: Vec<&ToolReport> = run
        .events
        .iter()
        .filter_map(|e| match e {
            AgentEvent::Tool(r) => Some(r),
            _ => None,
        })
        .collect();
    assert_eq!(tools[0].origins, [PriceOrigin::Trade]);
    assert_eq!(tools[0].network, Some(NetworkUse::Trade));
    assert!(!tools[1].ok);
}

#[tokio::test]
async fn no_trade_permit_while_the_setting_is_off() {
    let call = [(
        "price_item",
        json!({"item": {"kind": "slot", "slot": "Body Armour"}}),
    )];
    let provider = Scripted::new(vec![Ok(tool_calls(&call)), Ok(answer("no"))]);
    let backend = FakeBackend::default();
    let run = run(
        &provider,
        &backend,
        "price my chest",
        TurnLimits::from_settings(true, false),
    )
    .await;
    run.outcome.unwrap();
    assert!(!backend.seen()[0].1);
}

#[tokio::test]
async fn call_limit_stops_tools_and_forces_a_text_answer() {
    let nine: Vec<(&str, Value)> = (0..9).map(|_| ("build_cost", json!({}))).collect();
    let provider = Scripted::new(vec![Ok(tool_calls(&nine)), Ok(answer("enough"))]);
    let backend = FakeBackend::default();
    let run = run(&provider, &backend, "loop", trade_on()).await;
    let outcome = run.outcome.unwrap();
    assert_eq!(outcome.text, "enough");
    assert_eq!(
        backend.seen().len(),
        usize::from(TurnLimits::MAX_TOOL_CALLS)
    );
    let results = results_of(&run.conversation.messages()[2]);
    assert_eq!(results.len(), 9, "every tool_use gets a result");
    assert_eq!(results[8].0["error"], "too_many_calls");
    let requests = provider.requests();
    assert!(requests[0].1, "tools allowed at first");
    assert!(!requests[1].1, "no tools once the budget is spent");
}

#[tokio::test]
async fn a_model_that_never_stops_calling_tools_is_cut_off() {
    let script = (0..20)
        .map(|_| Ok(tool_calls(&[("send_keys", json!({}))])))
        .collect();
    let provider = Scripted::new(script);
    let backend = FakeBackend::default();
    let run = run(&provider, &backend, "?", trade_on()).await;
    assert_eq!(run.outcome.unwrap_err(), AgentError::TooManyRounds);
    assert!(backend.seen().is_empty());
    assert!(run.conversation.messages().is_empty(), "rolled back");
}

#[tokio::test]
async fn unknown_tools_and_bad_inputs_never_reach_the_backend() {
    let calls = [
        ("read_clipboard", json!({})),
        ("craft_plan", json!({})),
        ("price_item", json!({"item": {"kind": "clipboard"}})),
    ];
    let provider = Scripted::new(vec![Ok(tool_calls(&calls)), Ok(answer("can't"))]);
    let backend = FakeBackend::default();
    let run = run(&provider, &backend, "read my clipboard", trade_on()).await;
    run.outcome.unwrap();
    assert!(backend.seen().is_empty());
    let results = results_of(&run.conversation.messages()[2]);
    assert_eq!(results[0].0["error"], "unknown_tool");
    assert_eq!(results[1].0["error"], "invalid_input");
    assert_eq!(results[2].0["error"], "invalid_input");
    assert!(results.iter().all(|(_, is_error)| *is_error));
}

#[tokio::test]
async fn tool_errors_go_back_to_the_model() {
    let provider = Scripted::new(vec![
        Ok(tool_calls(&[
            ("build_summary", json!({})),
            ("price_item", json!({"item": {"kind": "last_checked"}})),
            ("craft_plan", json!({"slot": "Helmet"})),
        ])),
        Ok(answer("import a build first")),
    ]);
    let backend = FakeBackend {
        no_build: true,
        ..FakeBackend::default()
    };
    let run = run(&provider, &backend, "what do I have?", trade_on()).await;
    assert_eq!(run.outcome.unwrap().text, "import a build first");
    let results = results_of(&run.conversation.messages()[2]);
    assert_eq!(
        results[0].0,
        json!({"error": "no_build", "message": "no build imported"})
    );
    assert_eq!(results[1].0["error"], "no_item");
    assert_eq!(results[2].0["error"], "no_build");
    // The next request carried the results.
    let requests = provider.requests();
    assert_eq!(requests[1].0.len(), 3);
}

#[tokio::test]
async fn not_available_yet_is_passed_through() {
    let provider = Scripted::new(vec![
        Ok(tool_calls(&[("craft_plan", json!({"slot": "Helmet"}))])),
        Ok(answer("not yet")),
    ]);
    let backend = FakeBackend::default();
    let run = run(&provider, &backend, "craft my helmet", trade_on()).await;
    run.outcome.unwrap();
    let results = results_of(&run.conversation.messages()[2]);
    assert_eq!(
        results[0].0,
        json!({"error": "failed", "message": "not available yet"})
    );
}

#[tokio::test]
async fn progress_only_with_the_sharing_opt_in() {
    for (log, share, expect) in [
        (false, false, false),
        (true, false, false),
        (false, true, false),
        (true, true, true),
    ] {
        let provider = Scripted::new(vec![
            Ok(tool_calls(&[("build_summary", json!({}))])),
            Ok(answer("ok")),
        ]);
        let backend = FakeBackend::default();
        let limits = TurnLimits::from_settings(false, false).with_progress_sharing(log, share);
        let run = run(&provider, &backend, "where am I?", limits).await;
        run.outcome.unwrap();
        assert_eq!(backend.seen()[0].2, expect);
        let results = results_of(&run.conversation.messages()[2]);
        let progress = &results[0].0["result"]["progress"];
        assert_eq!(progress.is_null(), !expect, "log {log}, share {share}");
        if expect {
            assert_eq!(progress["level"], 41);
            assert!(progress.get("character").is_none());
        }
    }
}

#[tokio::test]
async fn provider_error_rolls_the_message_back() {
    let provider = Scripted::new(vec![
        Ok(tool_calls(&[("build_cost", json!({}))])),
        Err(ProviderError::Overloaded),
    ]);
    let backend = FakeBackend::default();
    let mut conversation = Conversation::default();
    conversation.messages.push(Message::user_text("earlier"));
    conversation.messages.push(Message {
        role: Role::Assistant,
        content: vec![Block::Text("hi".into())],
    });
    let cancel = AtomicBool::new(false);
    let err = run_turn(
        &provider,
        &backend,
        &mut conversation,
        "now",
        config(trade_on()),
        &mut |_| {},
        &cancel,
    )
    .await
    .unwrap_err();
    assert_eq!(err, AgentError::Provider(ProviderError::Overloaded));
    assert_eq!(conversation.messages().len(), 2);
}

#[tokio::test]
async fn an_empty_refusal_is_not_stored() {
    let provider = Scripted::new(vec![
        Ok(answer("first")),
        Ok(Response {
            content: Vec::new(),
            stop: StopReason::Refusal,
            usage: Usage::default(),
        }),
        Ok(answer("third")),
    ]);
    let backend = FakeBackend::default();
    let mut conversation = Conversation::default();
    let cancel = AtomicBool::new(false);
    for question in ["one", "two"] {
        run_turn(
            &provider,
            &backend,
            &mut conversation,
            question,
            config(trade_on()),
            &mut |_| {},
            &cancel,
        )
        .await
        .unwrap();
    }
    // The refused exchange left nothing behind: no empty assistant message, and the
    // refused question is not sent again.
    assert_eq!(conversation.messages().len(), 2);
    assert!(
        conversation
            .messages()
            .iter()
            .all(|m| !m.content.is_empty())
    );
    let outcome = run_turn(
        &provider,
        &backend,
        &mut conversation,
        "three",
        config(trade_on()),
        &mut |_| {},
        &cancel,
    )
    .await
    .unwrap();
    assert_eq!(outcome.text, "third");
    let last_request = provider.requests().pop().unwrap().0;
    assert_eq!(last_request.len(), 3);
    assert!(last_request.iter().all(|m| !m.content.is_empty()));
}

#[tokio::test]
async fn cancel_stops_before_the_next_request() {
    let provider = Scripted::new(vec![Ok(answer("never"))]);
    let backend = FakeBackend::default();
    let mut conversation = Conversation::default();
    let cancel = AtomicBool::new(true);
    let err = run_turn(
        &provider,
        &backend,
        &mut conversation,
        "hi",
        config(trade_on()),
        &mut |_| {},
        &cancel,
    )
    .await
    .unwrap_err();
    assert_eq!(err, AgentError::Provider(ProviderError::Cancelled));
    assert!(provider.requests().is_empty());
    assert!(conversation.messages().is_empty());
}

#[tokio::test]
async fn text_streams_as_events() {
    let provider = Scripted::new(vec![Ok(answer("Hello exile"))]);
    let backend = FakeBackend::default();
    let run = run(&provider, &backend, "hi", trade_on()).await;
    assert_eq!(
        run.events,
        vec![AgentEvent::Text {
            text: "Hello exile".into()
        }]
    );
    assert_eq!(
        serde_json::to_value(&run.events[0]).unwrap(),
        json!({"kind": "text", "text": "Hello exile"})
    );
}

#[test]
fn trimming_keeps_whole_turns() {
    let mut conversation = Conversation::default();
    for i in 0..5 {
        conversation
            .messages
            .push(Message::user_text(format!("q{i}")));
        conversation.messages.push(Message {
            role: Role::Assistant,
            content: vec![Block::ToolUse {
                id: format!("t{i}"),
                name: "build_cost".into(),
                input: json!({}),
            }],
        });
        conversation.messages.push(Message {
            role: Role::User,
            content: vec![Block::ToolResult {
                tool_use_id: format!("t{i}"),
                content: "{}".into(),
                is_error: false,
            }],
        });
        conversation.messages.push(Message {
            role: Role::Assistant,
            content: vec![Block::Text(format!("a{i}"))],
        });
    }
    conversation.trim(2);
    let messages = conversation.messages();
    assert_eq!(messages.len(), 8);
    assert_eq!(messages[0].text(), "q3");
    assert!(messages[0].starts_turn());
}

#[test]
fn tool_stream_fixture_parses_into_a_typed_call() {
    let (response, _) =
        crate::anthropic::assemble(include_str!("../tests/fixtures/tool_use.sse")).unwrap();
    let Block::ToolUse { name, input, .. } = &response.content[1] else {
        panic!("no tool call");
    };
    let call: ToolCall = serde_json::from_value(json!({"name": name, "input": input})).unwrap();
    assert_eq!(
        call,
        ToolCall::PriceItem {
            item: ItemRef::Slot {
                slot: "Body Armour".into()
            }
        }
    );
}
