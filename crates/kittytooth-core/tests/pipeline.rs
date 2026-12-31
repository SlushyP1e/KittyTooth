//! End-to-end: mock sensor → engine → OSC over real UDP → local listener.
//! Asserts exact addresses, OSC types and values for every preset, plus beat events,
//! disconnect behaviour, stale detection, reconnect backoff, rate limiting, chatbox,
//! OSCQuery avatar-change resend, latency and the OBS overlay.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use kittytooth_core::config::{
    ChatboxConfig, Config, CustomMapping, DisconnectBehavior, Metric, OscTarget, Preset, RememberedDevice,
    Trigger, TriggerWhen, ValueKind,
};
use kittytooth_core::engine::{self, ConnState, EngineHandle, EngineOptions};
use kittytooth_core::hrm::SensorContact;
use kittytooth_core::osc::oscquery::VrchatEndpoint;
use kittytooth_core::sensor::mock::{MockBackend, MockDevice, MockStep};
use rosc::{OscPacket, OscType};
use tokio::net::UdpSocket;

type Msgs = Arc<Mutex<Vec<(Instant, String, Vec<OscType>)>>>;

struct Listener {
    port: u16,
    msgs: Msgs,
    _task: tokio::task::JoinHandle<()>,
}

fn flatten(p: OscPacket, out: &mut Vec<rosc::OscMessage>) {
    match p {
        OscPacket::Message(m) => out.push(m),
        OscPacket::Bundle(b) => b.content.into_iter().for_each(|c| flatten(c, out)),
    }
}

impl Listener {
    async fn new() -> Self {
        let sock = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let port = sock.local_addr().unwrap().port();
        let msgs: Msgs = Arc::default();
        let m2 = msgs.clone();
        let task = tokio::spawn(async move {
            let mut buf = vec![0u8; 4096];
            loop {
                let Ok((n, _)) = sock.recv_from(&mut buf).await else {
                    continue;
                };
                let (_, pkt) = rosc::decoder::decode_udp(&buf[..n]).expect("valid OSC");
                let mut v = Vec::new();
                flatten(pkt, &mut v);
                let now = Instant::now();
                let mut g = m2.lock().unwrap();
                for m in v {
                    g.push((now, m.addr, m.args));
                }
            }
        });
        Self {
            port,
            msgs,
            _task: task,
        }
    }

    fn last(&self, addr: &str) -> Option<OscType> {
        self.msgs
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|(_, a, _)| a == addr)
            .map(|(_, _, v)| v[0].clone())
    }

    fn values(&self, addr: &str) -> Vec<OscType> {
        self.msgs
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, a, _)| a == addr)
            .map(|(_, _, v)| v[0].clone())
            .collect()
    }

    fn all(&self) -> Vec<(Instant, String, Vec<OscType>)> {
        self.msgs.lock().unwrap().clone()
    }

    fn len(&self) -> usize {
        self.msgs.lock().unwrap().len()
    }

    async fn wait_for(&self, timeout: Duration, f: impl Fn(&Listener) -> bool) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if f(self) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        f(self)
    }
}

fn target(id: &str, port: u16, preset: Preset) -> OscTarget {
    OscTarget {
        id: id.into(),
        name: id.into(),
        host: "127.0.0.1".into(),
        port,
        enabled: true,
        preset,
        custom: vec![],
        use_oscquery: false,
        chatbox: true,
        range: None,
    }
}

fn base_config(targets: Vec<OscTarget>) -> Config {
    let mut c = Config::default();
    c.osc.targets = targets;
    c.osc.oscquery = false;
    c.device.demo_device = false;
    c.device.last_device = Some(RememberedDevice {
        id: "test:1".into(),
        name: "Test Strap".into(),
    });
    c.device.auto_connect = true;
    c
}

fn steady(n: usize, bpm: u16, rr: f64, gap_ms: u64) -> Vec<MockStep> {
    let mut v = vec![MockStep::Battery(80)];
    for _ in 0..n {
        v.push(MockStep::hr_rr(bpm, &[rr]));
        v.push(MockStep::wait_ms(gap_ms));
    }
    v
}

fn start(cfg: Config, steps: Vec<MockStep>) -> (EngineHandle, Arc<MockBackend>) {
    let backend = Arc::new(MockBackend::new(vec![MockDevice::scripted(
        "test:1",
        "Test Strap",
        steps,
    )]));
    let h = engine::start(
        cfg,
        None,
        backend.clone(),
        EngineOptions {
            mdns: false,
            // Reconnect on silence right after the stale timeout, as before the BLE floor.
            ble_link_floor: Duration::ZERO,
            ..Default::default()
        },
    );
    (h, backend)
}

fn f(v: f32) -> OscType {
    OscType::Float(v)
}

const KT: &str = "/avatar/parameters/KittyTooth/";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn kittytooth_preset_exact_values() {
    let l = Listener::new().await;
    let (h, _) = start(
        base_config(vec![target("t", l.port, Preset::KittyTooth)]),
        steady(20, 72, 833.0, 100),
    );
    assert!(
        l.wait_for(Duration::from_secs(5), |l| l.last(&format!("{KT}HR"))
            == Some(OscType::Int(72))
            && l.last(&format!("{KT}Battery")).is_some())
            .await
    );
    let k = |n: &str| {
        l.last(&format!("{KT}{n}"))
            .unwrap_or_else(|| panic!("missing {n}"))
    };
    assert_eq!(k("HR"), OscType::Int(72));
    assert_eq!(k("Normalized"), f(((72.0f64 - 40.0) / 160.0) as f32));
    assert_eq!(k("Percent"), f((72.0f64 / 190.0) as f32));
    assert_eq!(k("Ones"), OscType::Int(2));
    assert_eq!(k("Tens"), OscType::Int(7));
    assert_eq!(k("Hundreds"), OscType::Int(0));
    assert_eq!(k("Connected"), OscType::Bool(true));
    assert_eq!(k("Zone"), OscType::Int(0));
    assert_eq!(k("Battery"), f(0.8));
    assert_eq!(k("Alert"), OscType::Int(0)); // alerts are off by default
    assert!(matches!(k("HRV"), OscType::Float(v) if (0.0..=1.0).contains(&v)));
    // Beats from RR intervals: Beat toggles, BeatPulse goes true then false.
    assert!(
        l.wait_for(Duration::from_secs(3), |l| {
            let b = l.values(&format!("{KT}Beat"));
            let p = l.values(&format!("{KT}BeatPulse"));
            b.contains(&OscType::Bool(true))
                && b.contains(&OscType::Bool(false))
                && p.contains(&OscType::Bool(true))
                && p.contains(&OscType::Bool(false))
        })
        .await,
        "beat toggles and pulses"
    );
    // Every address is in the KittyTooth namespace and has the documented type.
    for (_, addr, args) in l.all() {
        assert!(addr.starts_with(KT), "{addr}");
        let name = &addr[KT.len()..];
        let ok = match name {
            "HR" | "Ones" | "Tens" | "Hundreds" | "Zone" | "Alert" => matches!(args[0], OscType::Int(_)),
            "Normalized" | "Percent" | "HRV" | "Battery" => matches!(args[0], OscType::Float(_)),
            "Connected" | "Beat" | "BeatPulse" => matches!(args[0], OscType::Bool(_)),
            other => panic!("unexpected parameter {other}"),
        };
        assert!(ok, "{name} has wrong type {:?}", args[0]);
    }
    let s = h.snapshot();
    assert_eq!(s.state, ConnState::Connected);
    assert!(s.latency.samples > 0);
    assert!(s.latency.avg_us < 10_000, "avg latency {} us", s.latency.avg_us);
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hrtovrchat_preset_exact_values() {
    let l = Listener::new().await;
    let (h, _) = start(
        base_config(vec![target("t", l.port, Preset::HrToVrchat)]),
        steady(20, 128, 469.0, 100),
    );
    let p = |n: &str| format!("/avatar/parameters/{n}");
    assert!(
        l.wait_for(Duration::from_secs(5), |l| l.last(&p("HR"))
            == Some(OscType::Int(128)))
            .await
    );
    let pct = (128.0f64 / 255.0) as f32;
    let k = |n: &str| l.last(&p(n)).unwrap_or_else(|| panic!("missing {n}"));
    assert_eq!(k("HR"), OscType::Int(128));
    assert_eq!(k("onesHR"), OscType::Int(8));
    assert_eq!(k("tensHR"), OscType::Int(2));
    assert_eq!(k("hundredsHR"), OscType::Int(1));
    assert_eq!(k("isHRConnected"), OscType::Bool(true));
    assert_eq!(k("isHRActive"), OscType::Bool(true));
    assert_eq!(k("HRPercent"), f(pct));
    assert_eq!(k("FullHRPercent"), f(((2.0 * 128.0f64 / 255.0) - 1.0) as f32));
    assert!(
        l.wait_for(Duration::from_secs(3), |l| {
            l.values(&p("isHRBeat")).contains(&OscType::Bool(true))
                && l.values(&p("HeartBeatToggle")).len() >= 2
        })
        .await
    );
    let allowed = [
        "HR",
        "onesHR",
        "tensHR",
        "hundredsHR",
        "isHRConnected",
        "isHRActive",
        "isHRBeat",
        "HeartBeatToggle",
        "HRPercent",
        "FullHRPercent",
    ];
    for (_, addr, _) in l.all() {
        let name = addr.strip_prefix("/avatar/parameters/").expect("avatar param");
        assert!(allowed.contains(&name), "unexpected {name}");
    }
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn iron_heart_preset_exact_values() {
    let l = Listener::new().await;
    let (h, _) = start(
        base_config(vec![target("t", l.port, Preset::IronHeart)]),
        steady(20, 128, 469.0, 100),
    );
    let p = |n: &str| format!("/avatar/parameters/{n}");
    assert!(
        l.wait_for(Duration::from_secs(5), |l| l.last(&p("HR"))
            == Some(OscType::Int(128)))
            .await
    );
    let k = |n: &str| l.last(&p(n)).unwrap_or_else(|| panic!("missing {n}"));
    assert_eq!(k("HR"), OscType::Int(128));
    assert_eq!(k("floatHR"), f(((128.0f64 / 255.0) * 2.0 - 1.0) as f32));
    assert_eq!(k("isHRConnected"), OscType::Bool(true));
    assert_eq!(k("isHRReconnecting"), OscType::Bool(false));
    assert_eq!(k("HRBattery"), OscType::Int(80));
    assert_eq!(k("HRBatteryFloat"), f(0.8));
    assert_eq!(k("HRTwitchUp"), OscType::Bool(false));
    assert_eq!(k("HRTwitchDown"), OscType::Bool(false));
    assert_eq!(k("HRActivity"), OscType::Int(0));
    assert!(
        l.wait_for(Duration::from_secs(3), |l| {
            l.values(&p("isHRBeat")).contains(&OscType::Bool(true))
                && l.values(&p("HeartBeatToggle")).len() >= 2
        })
        .await
    );
    let allowed = [
        "HR",
        "floatHR",
        "isHRConnected",
        "isHRReconnecting",
        "isHRBeat",
        "HeartBeatToggle",
        "HRTwitchUp",
        "HRTwitchDown",
        "HRActivity",
        "HRBattery",
        "HRBatteryFloat",
    ];
    for (_, addr, _) in l.all() {
        let name = addr.strip_prefix("/avatar/parameters/").expect("avatar param");
        assert!(allowed.contains(&name), "unexpected {name}");
    }
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn vrcosc_preset_exact_values() {
    let l = Listener::new().await;
    let (h, _) = start(
        base_config(vec![target("t", l.port, Preset::Vrcosc)]),
        steady(20, 96, 625.0, 100),
    );
    let p = |n: &str| format!("/avatar/parameters/VRCOSC/Heartrate/{n}");
    assert!(
        l.wait_for(Duration::from_secs(5), |l| l.last(&p("Value"))
            == Some(OscType::Int(96)))
            .await
    );
    let k = |n: &str| l.last(&p(n)).unwrap_or_else(|| panic!("missing {n}"));
    assert_eq!(k("Enabled"), OscType::Bool(true));
    assert_eq!(k("Connected"), OscType::Bool(true));
    assert_eq!(k("Value"), OscType::Int(96));
    assert_eq!(k("Average"), OscType::Int(96));
    assert_eq!(k("Normalised"), f((96.0f64 / 240.0) as f32));
    assert_eq!(k("Units"), f(0.6));
    assert_eq!(k("Tens"), f(0.9));
    assert_eq!(k("Hundreds"), f(0.0));
    assert!(
        l.wait_for(Duration::from_secs(3), |l| l.values(&p("Beat")).len() >= 2)
            .await
    );
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn custom_preset_exact_values() {
    let l = Listener::new().await;
    let mut t = target("t", l.port, Preset::Custom);
    t.custom = vec![
        CustomMapping {
            address: "MyHeart".into(),
            metric: Metric::Hr,
            kind: ValueKind::Int,
        },
        CustomMapping {
            address: "/custom/hr_float".into(),
            metric: Metric::Hr,
            kind: ValueKind::Float,
        },
        CustomMapping {
            address: "Alive".into(),
            metric: Metric::Connected,
            kind: ValueKind::Bool,
        },
        CustomMapping {
            address: "Zone".into(),
            metric: Metric::Zone,
            kind: ValueKind::Int,
        },
    ];
    t.range = Some((50, 150));
    let (h, _) = start(base_config(vec![t]), steady(20, 100, 600.0, 100));
    assert!(
        l.wait_for(Duration::from_secs(5), |l| l.last("/avatar/parameters/MyHeart")
            == Some(OscType::Int(100)))
            .await
    );
    assert_eq!(l.last("/custom/hr_float"), Some(f(100.0)));
    assert_eq!(l.last("/avatar/parameters/Alive"), Some(OscType::Bool(true)));
    assert_eq!(l.last("/avatar/parameters/Zone"), Some(OscType::Int(1))); // 100/190 = 52.6 % of max HR
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn multiple_targets_receive_their_own_preset() {
    let a = Listener::new().await;
    let b = Listener::new().await;
    let (h, _) = start(
        base_config(vec![
            target("a", a.port, Preset::KittyTooth),
            target("b", b.port, Preset::Vrcosc),
        ]),
        steady(10, 80, 750.0, 100),
    );
    assert!(
        a.wait_for(Duration::from_secs(5), |l| l.last(&format!("{KT}HR"))
            == Some(OscType::Int(80)))
            .await
    );
    assert!(
        b.wait_for(Duration::from_secs(5), |l| l
            .last("/avatar/parameters/VRCOSC/Heartrate/Value")
            == Some(OscType::Int(80)))
            .await
    );
    assert!(a.all().iter().all(|(_, addr, _)| addr.starts_with(KT)));
    assert!(b.all().iter().all(|(_, addr, _)| addr.contains("VRCOSC")));
    h.shutdown().await;
}

/// Changing a target's preset in the running app switches the parameters it sends without a
/// restart (the old preset's messages must stop and the new one's must arrive).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn changing_a_preset_applies_immediately() {
    let l = Listener::new().await;
    let cfg = base_config(vec![target("t", l.port, Preset::KittyTooth)]);
    let (h, _) = start(cfg, steady(400, 80, 750.0, 50));
    assert!(
        l.wait_for(Duration::from_secs(5), |l| l.last(&format!("{KT}HR"))
            == Some(OscType::Int(80)))
            .await
    );

    let mut cfg = h.config();
    cfg.osc.targets[0].preset = Preset::HrToVrchat;
    h.set_config(cfg).await.unwrap();
    assert!(
        l.wait_for(Duration::from_secs(3), |l| l.last("/avatar/parameters/HR")
            == Some(OscType::Int(80)))
            .await,
        "new preset's parameters arrive after the switch"
    );
    let from = l.len();
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert!(
        l.all()[from..].iter().all(|(_, a, _)| !a.starts_with(KT)),
        "old preset's parameters stop"
    );
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn disconnect_sends_connected_false_once_and_holds() {
    let l = Listener::new().await;
    let (h, _) = start(
        base_config(vec![target("t", l.port, Preset::KittyTooth)]),
        steady(200, 70, 857.0, 50),
    );
    assert!(
        l.wait_for(Duration::from_secs(5), |l| l.last(&format!("{KT}HR"))
            == Some(OscType::Int(70)))
            .await
    );
    h.disconnect().await.unwrap();
    assert!(
        l.wait_for(Duration::from_secs(2), |l| l.last(&format!("{KT}Connected"))
            == Some(OscType::Bool(false)))
            .await
    );
    tokio::time::sleep(Duration::from_millis(2500)).await; // > 2 keepalive periods
    let falses = l
        .values(&format!("{KT}Connected"))
        .iter()
        .rev()
        .take_while(|v| **v == OscType::Bool(false))
        .count();
    assert_eq!(falses, 1, "Connected=false is sent exactly once");
    assert_eq!(
        l.last(&format!("{KT}HR")),
        Some(OscType::Int(70)),
        "hold last value"
    );
    assert_eq!(h.snapshot().state, ConnState::Idle);
    h.shutdown().await;
}

/// Disconnect means "stop": no reconnect attempts until the user connects again, and Forget
/// drops the remembered sensor so it isn't auto-connected on the next launch.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_disconnect_stops_retrying_until_connect_and_forget_clears_device() {
    let l = Listener::new().await;
    let (h, backend) = start(
        base_config(vec![target("t", l.port, Preset::KittyTooth)]),
        steady(400, 70, 857.0, 50),
    );
    let connected = |v: bool| move |l: &Listener| l.last(&format!("{KT}Connected")) == Some(OscType::Bool(v));
    assert!(l.wait_for(Duration::from_secs(5), connected(true)).await);
    h.disconnect().await.unwrap();
    assert!(l.wait_for(Duration::from_secs(2), connected(false)).await);
    let calls = backend.connect_calls();
    tokio::time::sleep(Duration::from_millis(3500)).await; // longer than the first backoff steps
    assert_eq!(backend.connect_calls(), calls, "no reconnects after Disconnect");
    assert_eq!(h.snapshot().state, ConnState::Idle);

    h.connect("test:1", "Test Strap").await.unwrap();
    assert!(l.wait_for(Duration::from_secs(5), connected(true)).await);
    assert_eq!(backend.connect_calls(), calls + 1);

    assert!(h.config().device.last_device.is_some());
    h.forget().await.unwrap();
    assert!(l.wait_for(Duration::from_secs(2), connected(false)).await);
    let gone = async {
        while h.config().device.last_device.is_some() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(2), gone)
        .await
        .expect("Forget clears the remembered device");
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn disconnect_send_zero_mode() {
    let l = Listener::new().await;
    let mut cfg = base_config(vec![target("t", l.port, Preset::HrToVrchat)]);
    cfg.osc.on_disconnect = DisconnectBehavior::SendZero;
    let (h, _) = start(cfg, steady(200, 70, 857.0, 50));
    let p = |n: &str| format!("/avatar/parameters/{n}");
    assert!(
        l.wait_for(Duration::from_secs(5), |l| l.last(&p("HR"))
            == Some(OscType::Int(70)))
            .await
    );
    h.disconnect().await.unwrap();
    assert!(
        l.wait_for(Duration::from_secs(2), |l| l.last(&p("HR"))
            == Some(OscType::Int(0))
            && l.last(&p("isHRConnected")) == Some(OscType::Bool(false))
            && l.last(&p("onesHR")) == Some(OscType::Int(0)))
            .await
    );
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stale_data_marks_disconnected_and_reconnects() {
    let l = Listener::new().await;
    let mut cfg = base_config(vec![target("t", l.port, Preset::KittyTooth)]);
    cfg.device.stale_timeout_secs = 2;
    // Two packets then silence.
    let (h, backend) = start(
        cfg,
        vec![MockStep::hr(75), MockStep::wait_ms(200), MockStep::hr(75)],
    );
    assert!(
        l.wait_for(Duration::from_secs(3), |l| l.last(&format!("{KT}HR"))
            == Some(OscType::Int(75)))
            .await
    );
    let t0 = Instant::now();
    assert!(
        l.wait_for(Duration::from_secs(4), |l| l.last(&format!("{KT}Connected"))
            == Some(OscType::Bool(false)))
            .await
    );
    let waited = t0.elapsed();
    assert!(
        waited >= Duration::from_millis(1500),
        "stale too early: {waited:?}"
    );
    // Reconnect happens automatically (backoff 1 s), and data flows again.
    let reconnected = async {
        while backend.connect_calls() < 2 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(4), reconnected)
        .await
        .expect("reconnect attempt");
    assert!(
        l.wait_for(Duration::from_secs(3), |l| l.last(&format!("{KT}Connected"))
            == Some(OscType::Bool(true)))
            .await
    );
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reconnect_backoff_after_failures() {
    let l = Listener::new().await;
    let backend = Arc::new(MockBackend::new(vec![MockDevice::scripted(
        "test:1",
        "Test Strap",
        steady(100, 70, 857.0, 100),
    )]));
    backend.fail_next_connects(3);
    let t0 = Instant::now();
    let h = engine::start(
        base_config(vec![target("t", l.port, Preset::KittyTooth)]),
        None,
        backend.clone(),
        EngineOptions {
            mdns: false,
            ..Default::default()
        },
    );
    // Attempts at ~0 s, +1 s, +2 s, +4 s → success at ~7 s.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(backend.connect_calls(), 1);
    let s = h.snapshot();
    assert_eq!(s.state, ConnState::Reconnecting);
    assert_eq!(s.error.as_ref().map(|e| e.code.as_str()), Some("connect_timeout"));
    assert!(
        l.wait_for(Duration::from_secs(12), |l| l.last(&format!("{KT}HR"))
            == Some(OscType::Int(70)))
            .await
    );
    let took = t0.elapsed();
    assert_eq!(backend.connect_calls(), 4);
    assert!(
        took >= Duration::from_millis(6500) && took < Duration::from_secs(12),
        "{took:?}"
    );
    assert_eq!(h.snapshot().state, ConnState::Connected);
    assert!(h.snapshot().error.is_none());
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn link_loss_reconnects_without_user_action() {
    let l = Listener::new().await;
    let steps = vec![
        MockStep::hr(70),
        MockStep::wait_ms(100),
        MockStep::hr(70),
        MockStep::LinkLost,
    ];
    let (h, backend) = start(base_config(vec![target("t", l.port, Preset::KittyTooth)]), steps);
    assert!(
        l.wait_for(Duration::from_secs(3), |l| l
            .values(&format!("{KT}Connected"))
            .contains(&OscType::Bool(false)))
            .await
    );
    let r = async {
        while backend.connect_calls() < 3 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(6), r)
        .await
        .expect("keeps reconnecting");
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rate_limit_never_exceeded_under_flood() {
    let l = Listener::new().await;
    let mut steps = vec![];
    for i in 0..300u16 {
        steps.push(MockStep::hr_rr(60 + (i % 100), &[400.0]));
        steps.push(MockStep::wait_ms(10));
    }
    let (h, _) = start(base_config(vec![target("t", l.port, Preset::KittyTooth)]), steps);
    tokio::time::sleep(Duration::from_secs(4)).await;
    let all = l.all();
    assert!(all.len() > 40, "got {} messages", all.len());
    for (i, (t, _, _)) in all.iter().enumerate() {
        let in_window = all[i..]
            .iter()
            .take_while(|(x, _, _)| *x < *t + Duration::from_millis(950))
            .count();
        assert!(in_window <= 20, "{in_window} messages within one second");
    }
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn keepalive_resends_every_second() {
    let l = Listener::new().await;
    // One packet per 300 ms with identical values; keepalive should still refresh HR.
    let (h, _) = start(
        base_config(vec![target("t", l.port, Preset::KittyTooth)]),
        steady(30, 70, 857.0, 300),
    );
    tokio::time::sleep(Duration::from_millis(3600)).await;
    let n = l.values(&format!("{KT}HR")).len();
    assert!((3..=6).contains(&n), "HR sent {n} times in 3.6 s");
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spikes_out_of_range_and_contact_loss_are_filtered() {
    let l = Listener::new().await;
    let mut cfg = base_config(vec![target("t", l.port, Preset::KittyTooth)]);
    cfg.device.stale_timeout_secs = 2;
    let mut steps = vec![
        MockStep::hr(70),
        MockStep::wait_ms(100),
        MockStep::hr(71),
        MockStep::wait_ms(100),
        MockStep::hr(200), // single-sample spike
        MockStep::wait_ms(100),
        MockStep::hr(72),
        MockStep::wait_ms(100),
        MockStep::hr(20), // impossible
        MockStep::wait_ms(100),
        MockStep::Raw(vec![0x10, 0xFA]), // 250, valid edge but a spike vs 72
        MockStep::wait_ms(100),
        MockStep::hr(73),
        MockStep::wait_ms(100),
    ];
    // Then lose skin contact for longer than the stale timeout, while packets keep flowing.
    for _ in 0..30 {
        steps.push(MockStep::Hr {
            bpm: 0,
            rr_ms: vec![],
            contact: SensorContact::NotDetected,
        });
        steps.push(MockStep::wait_ms(100));
    }
    let (h, backend) = start(cfg, steps);
    assert!(
        l.wait_for(Duration::from_secs(3), |l| l.last(&format!("{KT}HR"))
            == Some(OscType::Int(73)))
            .await
    );
    let hrs = l.values(&format!("{KT}HR"));
    assert!(
        !hrs.contains(&OscType::Int(200))
            && !hrs.contains(&OscType::Int(20))
            && !hrs.contains(&OscType::Int(250))
    );
    assert!(
        l.wait_for(Duration::from_secs(4), |l| l.last(&format!("{KT}Connected"))
            == Some(OscType::Bool(false)))
            .await,
        "sustained contact loss marks disconnected"
    );
    assert_eq!(backend.connect_calls(), 1, "packets still flowing: no reconnect");
    assert_eq!(h.snapshot().state, ConnState::NoData);
    assert!(h.snapshot().rejected_spikes >= 1);
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn chatbox_template_and_min_interval() {
    let l = Listener::new().await;
    let mut cfg = base_config(vec![target("t", l.port, Preset::KittyTooth)]);
    cfg.osc.chatbox = ChatboxConfig {
        enabled: true,
        template: "{hr} bpm".into(),
        interval_secs: 2.0,
        silent: true,
    };
    let mut steps = vec![];
    for i in 0..60u16 {
        steps.push(MockStep::hr(70 + (i / 10)));
        steps.push(MockStep::wait_ms(100));
    }
    let (h, _) = start(cfg, steps);
    tokio::time::sleep(Duration::from_millis(4600)).await;
    let chats: Vec<_> = l
        .all()
        .into_iter()
        .filter(|(_, a, _)| a == "/chatbox/input")
        .collect();
    assert!(chats.len() >= 2, "got {} chatbox messages", chats.len());
    for w in chats.windows(2) {
        assert!(
            w[1].0 - w[0].0 >= Duration::from_millis(1950),
            "chatbox sent too fast"
        );
    }
    let (_, _, args) = &chats[0];
    assert_eq!(args.len(), 3);
    assert!(matches!(&args[0], OscType::String(s) if s.ends_with(" bpm")));
    assert_eq!(args[1], OscType::Bool(true));
    assert_eq!(args[2], OscType::Bool(false), "silent: no notification sound");
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_sweep_works_without_sensor() {
    let l = Listener::new().await;
    let mut cfg = base_config(vec![target("t", l.port, Preset::KittyTooth)]);
    cfg.device.last_device = None;
    let backend = Arc::new(MockBackend::new(vec![]));
    let h = engine::start(
        cfg,
        None,
        backend,
        EngineOptions {
            mdns: false,
            ..Default::default()
        },
    );
    tokio::time::sleep(Duration::from_millis(200)).await;
    h.test_sweep(true).await.unwrap();
    assert!(
        l.wait_for(Duration::from_secs(6), |l| l
            .values(&format!("{KT}HR"))
            .iter()
            .any(|v| matches!(v, OscType::Int(x) if *x > 100)))
            .await
    );
    assert_eq!(l.last(&format!("{KT}Connected")), Some(OscType::Bool(true)));
    assert!(l.values(&format!("{KT}Beat")).len() >= 2);
    assert!(h.osc_log().iter().any(|e| e.test));
    assert!(h.snapshot().test_sweep);
    h.test_sweep(false).await.unwrap();
    assert!(
        l.wait_for(Duration::from_secs(2), |l| l.last(&format!("{KT}Connected"))
            == Some(OscType::Bool(false)))
            .await
    );
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn avatar_change_via_oscquery_resends_after_read() {
    let l = Listener::new().await;
    let mut cfg = base_config(vec![target("t", l.port, Preset::KittyTooth)]);
    cfg.osc.oscquery = true;
    cfg.osc.keepalive_ms = 0; // so only the avatar change can cause a resend
    let (h, _) = start(cfg, steady(100, 70, 857.0, 400));
    assert!(
        l.wait_for(Duration::from_secs(3), |l| l.last(&format!("{KT}HR"))
            == Some(OscType::Int(70)))
            .await
    );
    let osc_port = h.snapshot().oscquery.osc_port.expect("oscquery osc port");
    tokio::time::sleep(Duration::from_millis(300)).await;
    let before = l.values(&format!("{KT}Zone")).len();
    let sock = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let pkt = rosc::encoder::encode(&OscPacket::Message(rosc::OscMessage {
        addr: "/avatar/change".into(),
        args: vec![OscType::String("avtr_123".into())],
    }))
    .unwrap();
    sock.send_to(&pkt, SocketAddr::from(([127, 0, 0, 1], osc_port)))
        .await
        .unwrap();
    assert!(
        l.wait_for(Duration::from_secs(10), |l| l.values(&format!("{KT}Zone")).len()
            > before)
            .await,
        "unchanged params resume after the avatar read"
    );
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn overlay_serves_html_and_state() {
    let l = Listener::new().await;
    let (h, _) = start(
        base_config(vec![target("t", l.port, Preset::KittyTooth)]),
        steady(50, 66, 909.0, 100),
    );
    assert!(l.wait_for(Duration::from_secs(3), |l| l.len() > 0).await);
    let srv = kittytooth_core::overlay::start(h.clone(), 0).await.unwrap();
    assert!(srv.url().ends_with("/overlay"));
    let (s, body) = kittytooth_core::http::get(srv.addr, "/overlay", Duration::from_secs(2))
        .await
        .unwrap();
    assert_eq!(s, 200);
    let html = String::from_utf8(body).unwrap();
    assert!(html.contains("EventSource") && html.contains("background: transparent"));
    let (s, font) =
        kittytooth_core::http::get(srv.addr, "/fonts/bricolage-800.woff2", Duration::from_secs(2))
            .await
            .unwrap();
    assert_eq!(s, 200);
    assert_eq!(&font[..4], b"wOF2");
    tokio::time::sleep(Duration::from_millis(300)).await;
    let (s, body) = kittytooth_core::http::get(srv.addr, "/api/state", Duration::from_secs(2))
        .await
        .unwrap();
    assert_eq!(s, 200);
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(v["bpm"], 66);
    assert_eq!(v["connected"], true);
    // A second server on the same port reports a friendly error.
    let err = kittytooth_core::overlay::start(h.clone(), srv.addr.port())
        .await
        .err()
        .unwrap();
    assert_eq!(err.code(), "port_in_use");
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn readings_are_recorded_to_session_history() {
    let dir = std::env::temp_dir().join(format!("kittytooth-pipeline-history-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let backend = Arc::new(MockBackend::new(vec![MockDevice::scripted(
        "test:1",
        "Test Strap",
        steady(60, 72, 833.0, 100),
    )]));
    let h = engine::start(
        base_config(vec![]),
        None,
        backend,
        EngineOptions {
            mdns: false,
            history_dir: Some(dir.clone()),
            ..Default::default()
        },
    );
    let store = h.sessions().expect("history is set up").clone();
    let deadline = Instant::now() + Duration::from_secs(5);
    while store.list().first().is_none_or(|s| s.samples < 2) && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let live = store.list();
    assert_eq!(live.len(), 1);
    assert!(live[0].active);
    assert_eq!(live[0].device.as_deref(), Some("Test Strap"));
    assert_eq!(live[0].max_bpm, 72);
    let session = store.load(&live[0].id).unwrap();
    assert!(session.samples.iter().any(|s| s.rr_ms.contains(&833)));
    // Reset session ends it; a few seconds is too short to keep.
    h.reset_session().await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while store.active_id().is_some() && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    // The next reading starts a new session unless recording is off.
    let mut cfg = h.config();
    cfg.history.enabled = false;
    h.set_config(cfg).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(store.list().is_empty(), "{:?}", store.list());
    h.shutdown().await;
    let _ = std::fs::remove_dir_all(&dir);
}

/// Phone apps that relay a watch (e.g. HeartCast on an iPhone) send a reading every few seconds,
/// not every second. The link must stay up and "Connected" must not flicker once the pace is
/// learned, instead of reconnecting after every quiet stretch longer than the stale timeout.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn slow_sender_stays_connected() {
    let l = Listener::new().await;
    let mut cfg = base_config(vec![target("t", l.port, Preset::KittyTooth)]);
    cfg.device.stale_timeout_secs = 2;
    let mut steps = Vec::new();
    for bpm in [70, 71, 72, 73, 74, 75, 76] {
        steps.push(MockStep::hr(bpm));
        steps.push(MockStep::wait_ms(1_800));
    }
    // After the first few readings the gaps are learned; later 3 s gaps must not go stale.
    for bpm in [77, 78, 79] {
        steps.push(MockStep::wait_ms(1_200));
        steps.push(MockStep::hr(bpm));
    }
    let backend = Arc::new(MockBackend::new(vec![MockDevice::scripted(
        "test:1",
        "Slow Phone",
        steps,
    )]));
    let h = engine::start(
        cfg,
        None,
        backend.clone(),
        EngineOptions {
            mdns: false,
            ..Default::default()
        },
    );
    assert!(
        l.wait_for(Duration::from_secs(25), |l| l.last(&format!("{KT}HR"))
            == Some(OscType::Int(79)))
            .await,
        "all readings arrive"
    );
    assert_eq!(backend.connect_calls(), 1, "no reconnects for a slow sender");
    h.shutdown().await;
}

// ---------- VRChat avatar (OSCQuery) and triggers ----------

/// A fake VRChat OSCQuery server: answers `/avatar` with whatever tree is set.
struct FakeVrchat {
    addr: SocketAddr,
    tree: Arc<Mutex<String>>,
    _task: tokio::task::JoinHandle<()>,
}

impl FakeVrchat {
    async fn new(tree: String) -> Self {
        use tokio::io::AsyncWriteExt;
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let tree = Arc::new(Mutex::new(tree));
        let t = tree.clone();
        let task = tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = l.accept().await else {
                    continue;
                };
                let body = t.lock().unwrap().clone();
                tokio::spawn(async move {
                    let Ok(req) = kittytooth_core::http::read_request(&mut s).await else {
                        return;
                    };
                    let resp = if req.path == "/avatar" {
                        kittytooth_core::http::response(200, "application/json", body.as_bytes())
                    } else {
                        kittytooth_core::http::response(404, "text/plain", b"not found")
                    };
                    let _ = s.write_all(&resp).await;
                });
            }
        });
        Self {
            addr,
            tree,
            _task: task,
        }
    }
}

/// VRChat's `/avatar` node for an avatar with `params` (name, OSC type tag) plus built-ins.
fn avatar_tree(id: &str, params: &[(&str, &str)]) -> String {
    let mut contents = serde_json::Map::new();
    for (name, ty) in [("VRMode", "i"), ("AFK", "T")].iter().chain(params) {
        contents.insert(
            name.to_string(),
            serde_json::json!({ "FULL_PATH": format!("/avatar/parameters/{name}"), "ACCESS": 3, "TYPE": ty }),
        );
    }
    serde_json::json!({
        "FULL_PATH": "/avatar",
        "CONTENTS": {
            "change": { "FULL_PATH": "/avatar/change", "TYPE": "s", "VALUE": [id] },
            "parameters": { "FULL_PATH": "/avatar/parameters", "CONTENTS": contents }
        }
    })
    .to_string()
}

fn vrchat_engine(cfg: Config, steps: Vec<MockStep>, osc_port: u16, query: SocketAddr) -> EngineHandle {
    let backend = Arc::new(MockBackend::new(vec![MockDevice::scripted(
        "test:1",
        "Test Strap",
        steps,
    )]));
    engine::start(
        cfg,
        None,
        backend,
        EngineOptions {
            mdns: false,
            ble_link_floor: Duration::ZERO,
            static_vrchat: Some(VrchatEndpoint {
                service: "VRChat-Client-TEST._oscjson._tcp.local.".into(),
                ip: "127.0.0.1".parse().unwrap(),
                port: osc_port,
                local: true,
                query,
            }),
            ..Default::default()
        },
    )
}

/// The default VRChat target, with OSCQuery on, pointing at a manual port nothing listens on;
/// the discovered VRChat port takes over.
fn vrchat_config() -> Config {
    let mut t = target("vrchat", 9, Preset::KittyTooth);
    t.use_oscquery = true;
    let mut c = base_config(vec![t]);
    c.osc.oscquery = true;
    c
}

async fn until_snap(h: &EngineHandle, timeout: Duration, f: impl Fn(&engine::Snapshot) -> bool) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < timeout {
        if f(&h.snapshot()) {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    false
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn avatar_change_shield_pauses_output_until_read() {
    let l = Listener::new().await;
    let vrc = FakeVrchat::new(avatar_tree("avtr_one", &[("KittyTooth/HR", "i")])).await;
    let h = vrchat_engine(vrchat_config(), steady(100, 70, 857.0, 1000), l.port, vrc.addr);
    assert!(
        l.wait_for(Duration::from_secs(3), |l| l.last(&format!("{KT}HR"))
            == Some(OscType::Int(70)))
            .await
    );
    let before = l.len();
    let osc_port = h.snapshot().oscquery.osc_port.unwrap();
    let sock = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let pkt = rosc::encoder::encode(&OscPacket::Message(rosc::OscMessage {
        addr: "/avatar/change".into(),
        args: vec![OscType::String("avtr_two".into())],
    }))
    .unwrap();
    sock.send_to(&pkt, ("127.0.0.1", osc_port)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(l.len(), before, "avatar-change shield pauses output");
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn avatar_filter_sends_only_the_avatars_parameters_and_triggers() {
    let l = Listener::new().await;
    let vrc = FakeVrchat::new(avatar_tree(
        "avtr_one",
        &[
            ("KittyTooth/HR", "i"),
            ("KittyTooth/Connected", "T"),
            ("Blush", "T"),
        ],
    ))
    .await;
    let mut cfg = vrchat_config();
    cfg.osc.triggers = vec![Trigger {
        address: "Blush".into(),
        value: 100,
        ..Default::default()
    }];
    // A tight rate limit guarantees a backlog while everything is being sent (before the avatar
    // is read and right after it changes), so leftovers from that queue are caught below.
    cfg.osc.max_rate = 5;
    let h = vrchat_engine(cfg, steady(600, 120, 500.0, 50), l.port, vrc.addr);

    assert!(
        until_snap(&h, Duration::from_secs(3), |s| s
            .avatar
            .as_ref()
            .is_some_and(|a| a.fetched_ms.is_some()))
        .await,
        "avatar read over OSCQuery"
    );
    let a = h.snapshot().avatar.unwrap();
    assert_eq!((a.id.as_deref(), a.params), (Some("avtr_one"), 5));
    assert!(
        l.wait_for(Duration::from_secs(3), |l| l.last(&format!("{KT}HR"))
            == Some(OscType::Int(120))
            && l.last("/avatar/parameters/Blush") == Some(OscType::Bool(true)))
            .await
    );

    // From now on (incl. 1 s keepalives) only what the avatar has is sent.
    let from = l.len();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let sent: std::collections::BTreeSet<String> =
        l.all()[from..].iter().map(|(_, a, _)| a.clone()).collect();
    let allowed = [
        format!("{KT}HR"),
        format!("{KT}Connected"),
        "/avatar/parameters/Blush".to_string(),
    ];
    assert!(!sent.is_empty());
    assert!(sent.iter().all(|a| allowed.contains(a)), "unexpected: {sent:?}");

    // The preview shows what is skipped and why.
    let p = h.osc_preview().await.unwrap();
    let t = &p.targets[0];
    assert!(t.vrchat && t.filtering);
    let get = |a: &str| t.params.iter().find(|x| x.address == a).unwrap();
    let hr = get(&format!("{KT}HR"));
    assert_eq!(
        (hr.on_avatar, hr.avatar_kind, hr.sent),
        (Some(true), Some(ValueKind::Int), true)
    );
    let norm = get(&format!("{KT}Normalized"));
    assert_eq!((norm.on_avatar, norm.sent), (Some(false), false));
    assert_eq!(p.avatar_params.len(), 5);
    assert!(p.triggers[0].active);
    assert!(p.connected);

    // Avatar change: the new avatar has Normalized, so it starts arriving.
    *vrc.tree.lock().unwrap() = avatar_tree(
        "avtr_two",
        &[
            ("KittyTooth/HR", "i"),
            ("KittyTooth/Normalized", "f"),
            ("KittyTooth/Connected", "T"),
        ],
    );
    let osc_port = h.snapshot().oscquery.osc_port.unwrap();
    let sock = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let pkt =
        kittytooth_core::osc::encode_message("/avatar/change", vec![OscType::String("avtr_two".into())])
            .unwrap();
    sock.send_to(&pkt, ("127.0.0.1", osc_port)).await.unwrap();
    assert!(
        until_snap(&h, Duration::from_secs(4), |s| s.avatar.as_ref().is_some_and(
            |a| a.id.as_deref() == Some("avtr_two") && a.fetched_ms.is_some()
        ))
        .await
    );
    // Nothing the new avatar lacks may arrive once it is read, including messages that were
    // queued behind the rate limit while everything was being sent after the change.
    tokio::time::sleep(Duration::from_millis(50)).await;
    let from = l.len();
    tokio::time::sleep(Duration::from_millis(1300)).await;
    let sent: std::collections::BTreeSet<String> =
        l.all()[from..].iter().map(|(_, a, _)| a.clone()).collect();
    let allowed = [
        format!("{KT}HR"),
        format!("{KT}Normalized"),
        format!("{KT}Connected"),
    ];
    assert!(sent.contains(&format!("{KT}Normalized")), "{sent:?}");
    assert!(
        sent.iter().all(|a| allowed.contains(a)),
        "unexpected after the read: {sent:?}"
    );
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn avatar_switches_are_read_from_vrchat_files() {
    // VRChat's config for an avatar that is about to be worn: only the params it accepts.
    let dir = std::env::temp_dir().join(format!("kt-vrchat-pipeline-{}", uuid::Uuid::new_v4()));
    let avatars = dir.join("OSC").join("usr_test").join("Avatars");
    std::fs::create_dir_all(&avatars).unwrap();
    std::fs::write(
        avatars.join("avtr_file.json"),
        r#"{
            "id":"avtr_file","name":"File Avatar",
            "parameters":[
                {"name":"KittyTooth/HR","input":{"address":"/avatar/parameters/KittyTooth/HR","type":"Int"}},
                {"name":"KittyTooth/Normalized","input":{"address":"/avatar/parameters/KittyTooth/Normalized","type":"Float"}},
                {"name":"KittyTooth/Connected","input":{"address":"/avatar/parameters/KittyTooth/Connected","type":"Bool"}},
                {"name":"VelocityX","output":{"address":"/avatar/parameters/VelocityX","type":"Float"}}
            ]
        }"#,
    )
    .unwrap();
    let log = dir.join("output_log_test.txt");
    std::fs::write(&log, "2026.01.01 00:00:00 Log - starting\n").unwrap();

    let l = Listener::new().await;
    // OSCQuery still supplies the endpoint (so the target counts as VRChat), but the avatar
    // params come from the file after the log says the avatar changed.
    let server = FakeVrchat::new(avatar_tree(
        "avtr_server",
        &[("KittyTooth/HR", "i"), ("KittyTooth/Connected", "T")],
    ))
    .await;
    let mut cfg = vrchat_config();
    cfg.osc.max_rate = 10;
    let backend = Arc::new(MockBackend::new(vec![MockDevice::scripted(
        "test:1",
        "Test Strap",
        steady(700, 110, 545.0, 50),
    )]));
    let h = engine::start(
        cfg,
        None,
        backend,
        EngineOptions {
            mdns: false,
            ble_link_floor: Duration::ZERO,
            static_vrchat: Some(VrchatEndpoint {
                service: "VRChat-Client-TEST._oscjson._tcp.local.".into(),
                ip: "127.0.0.1".parse().unwrap(),
                port: l.port,
                local: true,
                query: server.addr,
            }),
            watch_vrchat: true,
            vrchat_dir: Some(dir.clone()),
            ..Default::default()
        },
    );
    assert!(
        until_snap(&h, Duration::from_secs(4), |s| s.avatar.as_ref().is_some_and(
            |a| a.id.as_deref() == Some("avtr_server") && a.fetched_ms.is_some()
        ))
        .await
    );
    // Normalized is skipped while the server-reported avatar lacks it.
    assert!(
        l.wait_for(Duration::from_secs(3), |l| l.last(&format!("{KT}HR"))
            == Some(OscType::Int(110)))
            .await
    );
    // Once the server-reported avatar settles, the filter skips Normalized (it lacks it).
    tokio::time::sleep(Duration::from_millis(800)).await;
    let from = l.len();
    tokio::time::sleep(Duration::from_millis(800)).await;
    assert!(
        l.all()[from..]
            .iter()
            .all(|(_, a, _)| a != &format!("{KT}Normalized")),
        "Normalized is not sent while the avatar lacks it"
    );

    // VRChat's log reports the switch; the config file has the new avatar's parameters.
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
    writeln!(
        f,
        "2026.01.01 00:00:05 Log        -  [Behaviour] Switching Me to avatar File Avatar"
    )
    .unwrap();
    drop(f);

    assert!(
        until_snap(&h, Duration::from_secs(5), |s| s.avatar.as_ref().is_some_and(
            |a| a.id.as_deref() == Some("avtr_file") && a.fetched_ms.is_some()
        ))
        .await,
        "the log avatar switch is read from the OSC config"
    );
    assert!(
        l.wait_for(Duration::from_secs(3), |l| l.all()[from..]
            .iter()
            .any(|(_, a, _)| a == &format!("{KT}Normalized")))
            .await,
        "the new avatar's parameters are sent after the switch"
    );
    let p = h.osc_preview().await.unwrap();
    assert_eq!(p.avatar_params.len(), 3, "only writable parameters are listed");
    h.shutdown().await;
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn triggers_turn_off_on_disconnect() {
    let l = Listener::new().await;
    let mut cfg = base_config(vec![target("t", l.port, Preset::KittyTooth)]);
    cfg.osc.triggers = vec![Trigger {
        address: "Sweat".into(),
        when: TriggerWhen::Zone,
        value: 3, // 70 % of 190 = 133 bpm
        ..Default::default()
    }];
    let (h, _) = start(cfg, steady(400, 140, 430.0, 50));
    let sweat = "/avatar/parameters/Sweat";
    assert!(
        l.wait_for(Duration::from_secs(3), |l| l.last(sweat)
            == Some(OscType::Bool(true)))
            .await
    );
    assert!(h.snapshot().triggers[0].active);
    h.disconnect().await.unwrap();
    assert!(
        l.wait_for(Duration::from_secs(2), |l| l.last(sweat)
            == Some(OscType::Bool(false)))
            .await,
        "a trigger never stays on without a live reading"
    );
    assert!(!h.snapshot().triggers[0].active);
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn everything_is_sent_when_the_avatar_is_unknown_or_the_filter_is_off() {
    // VRChat's OSCQuery server answers with something unreadable: send everything. (A server
    // that answers badly fails at once on every OS; a closed port takes ~2 s per try on Windows.)
    let l = Listener::new().await;
    let broken = FakeVrchat::new("<html>not an OSCQuery tree</html>".into()).await;
    let h = vrchat_engine(vrchat_config(), steady(400, 90, 660.0, 50), l.port, broken.addr);
    assert!(
        l.wait_for(Duration::from_secs(3), |l| l
            .last(&format!("{KT}Normalized"))
            .is_some())
            .await
    );
    assert!(
        until_snap(&h, Duration::from_secs(15), |s| s
            .avatar
            .as_ref()
            .is_some_and(|a| a.error.is_some() && !a.loading))
        .await,
        "the read failure is reported"
    );
    h.shutdown().await;

    // Avatar known, but the filter is off: everything is still sent.
    let l = Listener::new().await;
    let vrc = FakeVrchat::new(avatar_tree("avtr_one", &[("KittyTooth/HR", "i")])).await;
    let mut cfg = vrchat_config();
    cfg.osc.avatar_filter = false;
    let h = vrchat_engine(cfg, steady(400, 90, 660.0, 50), l.port, vrc.addr);
    assert!(
        until_snap(&h, Duration::from_secs(3), |s| s
            .avatar
            .as_ref()
            .is_some_and(|a| a.fetched_ms.is_some()))
        .await
    );
    let from = l.len();
    assert!(
        l.wait_for(Duration::from_secs(3), |l| l.all()[from..]
            .iter()
            .any(|(_, a, _)| a == &format!("{KT}Normalized")))
            .await
    );
    assert!(!h.osc_preview().await.unwrap().targets[0].filtering);
    h.shutdown().await;
}

/// A sensor that sends only BPM (no beat intervals) gets an HRV estimate from its heart rate on
/// the avatar's HRV parameter, labelled as an estimate in the snapshot; off sends 0 as before.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hrv_is_estimated_for_sensors_without_beat_intervals() {
    let bpm_only = || {
        (0..400)
            .flat_map(|_| [MockStep::hr(100), MockStep::wait_ms(50)])
            .collect::<Vec<_>>()
    };
    let hrv = format!("{KT}HRV");
    // 100 bpm -> about 12.3 ms -> 0.062 on the 0..1 (0-200 ms) parameter.
    let l = Listener::new().await;
    let (h, _) = start(
        base_config(vec![target("t", l.port, Preset::KittyTooth)]),
        bpm_only(),
    );
    assert!(
        l.wait_for(
            Duration::from_secs(5),
            |l| matches!(l.last(&hrv), Some(OscType::Float(v)) if v > 0.055 && v < 0.07)
        )
        .await,
        "estimated HRV reaches the avatar: {:?}",
        l.last(&hrv)
    );
    // The snapshot (what the UI shows) catches up on the next engine tick.
    assert!(until_snap(&h, Duration::from_secs(2), |s| s.hrv_estimate_ms == Some(12.0)).await);
    let s = h.snapshot();
    assert_eq!(s.hrv_ms, None, "nothing measured");
    assert!(!s.capabilities.rr);
    h.shutdown().await;

    let l = Listener::new().await;
    let mut cfg = base_config(vec![target("t", l.port, Preset::KittyTooth)]);
    cfg.processing.estimate_hrv = false;
    let (h, _) = start(cfg, bpm_only());
    assert!(
        l.wait_for(Duration::from_secs(3), |l| l.last(&format!("{KT}HR"))
            == Some(OscType::Int(100)))
            .await
    );
    tokio::time::sleep(Duration::from_millis(1500)).await; // past the 15 packets that show "no RR"
    assert_eq!(l.last(&hrv), Some(OscType::Float(0.0)));
    assert_eq!(h.snapshot().hrv_estimate_ms, None);
    h.shutdown().await;
}

/// The snapshot reports how often the source delivers a new reading.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn update_interval_reports_the_sources_pace() {
    let l = Listener::new().await;
    let (h, _) = start(
        base_config(vec![target("t", l.port, Preset::KittyTooth)]),
        steady(200, 70, 857.0, 200),
    );
    assert!(
        until_snap(&h, Duration::from_secs(5), |s| s
            .update_interval_ms
            .is_some_and(|ms| (190..=260).contains(&ms)))
        .await,
        "{:?}",
        h.snapshot().update_interval_ms
    );
    h.shutdown().await;
}
