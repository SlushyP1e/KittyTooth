// TypeScript mirror of the Rust types serialized by the backend (serde snake_case).

export interface UserError {
  code: string;
  title: string;
  message: string;
  fix: string;
}

export type ConnState = "idle" | "connecting" | "connected" | "no_data" | "reconnecting";
export type AdapterState = "ready" | "off" | "missing" | "unknown";
export type SensorContact = "not_supported" | "not_detected" | "detected";
export type BodySensorLocation = "other" | "chest" | "wrist" | "finger" | "hand" | "ear_lobe" | "foot" | "unknown";

export type SourceKind = "ble" | "ant" | "pulsoid" | "hyperate" | "osc" | "demo";
export type SecretKind = "pulsoid_token" | "hyperate_key";

/** What a source can report; missing items are "not available from this source". */
export interface Capabilities {
  rr: boolean;
  battery: boolean;
  contact: boolean;
}

export interface SlotStatus {
  role: "primary" | "backup";
  kind: SourceKind;
  label: string | null;
  state: ConnState;
  error: UserError | null;
  last_packet_ms: number | null;
  live: boolean;
}

export interface SecretStatus {
  kind: SecretKind;
  present: boolean;
  masked: string | null;
}

export interface DeviceInfo {
  id: string;
  name: string;
  location: BodySensorLocation | null;
  demo: boolean;
}

export interface RememberedDevice {
  id: string;
  name: string;
}

export interface SessionStats {
  min: number | null;
  max: number | null;
  avg: number | null;
  samples: number;
}

export interface TargetStats {
  sent: number;
  coalesced: number;
  errors: number;
  last_error: string | null;
}

export interface TargetStatus {
  id: string;
  name: string;
  enabled: boolean;
  dest: string | null;
  via_oscquery: boolean;
  stats: TargetStats;
}

export interface VrchatEndpoint {
  service: string;
  ip: string;
  port: number;
  local: boolean;
  /** VRChat's OSCQuery HTTP server, "ip:port". */
  query: string;
}

/** What KittyTooth knows about the current VRChat avatar (read over OSCQuery). */
export interface AvatarSummary {
  id: string | null;
  /** Parameters on the avatar, VRChat built-ins included; 0 while unknown. */
  params: number;
  fetched_ms: number | null;
  loading: boolean;
  /** Why it couldn't be read (everything is sent meanwhile). */
  error: string | null;
}

export interface AvatarParam {
  address: string;
  kind: ValueKind;
}

export type OscValue = { type: "int"; value: number } | { type: "float"; value: number } | { type: "bool"; value: boolean };
export type ParamRole = "beat" | "connection" | "trigger" | "value";

export interface PreviewParam {
  address: string;
  value: OscValue;
  role: ParamRole;
  /** The avatar has it; null while the avatar is unknown or it isn't an avatar parameter. */
  on_avatar: boolean | null;
  avatar_kind: ValueKind | null;
  /** Actually sent (false when the avatar filter skips it). */
  sent: boolean;
}

export interface PreviewTarget {
  id: string;
  name: string;
  vrchat: boolean;
  filtering: boolean;
  params: PreviewParam[];
}

export interface TriggerStatus {
  address: string;
  threshold_bpm: number;
  active: boolean;
}

/** Live parameter preview for the OSC page. */
export interface OscPreview {
  avatar: AvatarSummary | null;
  avatar_params: AvatarParam[];
  targets: PreviewTarget[];
  triggers: TriggerStatus[];
  zone: number;
  connected: boolean;
}

export type TriggerWhen = "bpm" | "zone";

export interface Trigger {
  enabled: boolean;
  /** Bool parameter; a bare name gets /avatar/parameters/. */
  address: string;
  when: TriggerWhen;
  /** BPM (30-250) or zone (1-5). */
  value: number;
}

export interface OscQueryStatus {
  active: boolean;
  mdns: boolean;
  http_port: number | null;
  osc_port: number | null;
  error: string | null;
}

export interface LatencyStats {
  last_us: number;
  avg_us: number;
  max_us: number;
  samples: number;
}

export interface Snapshot {
  state: ConnState;
  attempt: number;
  retry_at_ms: number | null;
  device: DeviceInfo | null;
  target: RememberedDevice | null;
  bpm: number | null;
  raw_bpm: number | null;
  data_valid: boolean;
  contact: SensorContact;
  stats: SessionStats;
  hrv_ms: number | null;
  /** HRV estimated from heart rate (source sends no beat intervals); for avatars, not saved. */
  hrv_estimate_ms: number | null;
  zone: number;
  max_hr: number;
  energy_kj: number | null;
  battery: number | null;
  last_packet_ms: number | null;
  /** Median gap between the live source's recent readings, ms (null until a few arrived). */
  update_interval_ms: number | null;
  adapter: AdapterState;
  error: UserError | null;
  scan_error: UserError | null;
  scanning: boolean;
  test_sweep: boolean;
  targets: TargetStatus[];
  vrchat: VrchatEndpoint | null;
  oscquery: OscQueryStatus;
  latency: LatencyStats;
  rejected_spikes: number;
  rejected_out_of_range: number;
  packets: number;
  source: SourceKind;
  live_source: SourceKind | null;
  fallback_active: boolean;
  capabilities: Capabilities;
  sources: SlotStatus[];
  /** High or low heart rate alert showing right now. */
  alert: AlertStatus | null;
  /** The VRChat avatar read over OSCQuery (null while VRChat isn't found). */
  avatar: AvatarSummary | null;
  triggers: TriggerStatus[];
}

export type AlertKind = "high" | "low";

export interface AlertStatus {
  kind: AlertKind;
  bpm: number;
  threshold: number;
  since_ms: number;
  test: boolean;
}

export interface AlertConfig {
  enabled: boolean;
  high_bpm: number;
  low_bpm: number;
  sustain_secs: number;
  repeat_secs: number;
  notify: boolean;
  sound: boolean;
  chatbox: boolean;
  high_text: string;
  low_text: string;
}

export interface AlertEvent {
  kind: AlertKind;
  bpm: number;
  threshold: number;
  repeat: boolean;
  test: boolean;
}

export interface DiscoveredDevice {
  id: string;
  name: string;
  rssi: number | null;
  has_hr_service: boolean;
  last_seen_ms: number;
  demo: boolean;
}

export interface HistoryPoint {
  t_ms: number;
  bpm: number;
  raw: number;
}

export interface OscLogEntry {
  seq: number;
  t_ms: number;
  target: string;
  address: string;
  value: string;
  kind: string;
  test: boolean;
}

export type Smoothing = "off" | "light" | "medium";
export type Preset = "kitty_tooth" | "hr_to_vrchat" | "iron_heart" | "vrcosc" | "custom";
export type ValueKind = "int" | "float" | "bool";
export type Metric =
  | "hr"
  | "hr_raw"
  | "normalized"
  | "normalized_signed"
  | "percent"
  | "ones"
  | "tens"
  | "hundreds"
  | "connected"
  | "beat_toggle"
  | "beat_pulse"
  | "zone"
  | "hrv_ms"
  | "hrv_normalized"
  | "battery"
  | "session_min"
  | "session_avg"
  | "session_max"
  | "alert";
export type DisconnectBehavior = "hold_last" | "send_zero";
export type Motion = "on" | "reduced" | "system";
export type Theme = "dark" | "light" | "system";
export type GraphRange = "60s" | "5m" | "session";
export type Retention = "days30" | "days90" | "days365" | "forever";

export interface HistoryConfig {
  enabled: boolean;
  retention: Retention;
  max_mb: number;
}

/** One saved session in the History list. */
export interface SessionSummary {
  id: string;
  start_ms: number;
  /** Time of the last valid reading. */
  end_ms: number;
  source: SourceKind;
  device: string | null;
  min_bpm: number;
  avg_bpm: number;
  max_bpm: number;
  samples: number;
  alerts: number;
  has_rr: boolean;
  /** Still being recorded. */
  active: boolean;
  bytes: number;
}

export interface SessionSample {
  t_ms: number;
  bpm: number;
  raw: number;
  rr_ms: number[];
}

export interface SessionAlert {
  t_ms: number;
  kind: AlertKind;
  bpm: number;
  threshold: number;
}

export interface HrvPoint {
  t_ms: number;
  rmssd_ms: number;
}

/** A whole saved session for the detail view. */
export interface Session {
  summary: SessionSummary;
  zones: Config["zones"];
  max_hr: number;
  samples: SessionSample[];
  alerts: SessionAlert[];
  /** Seconds in zones 0..5. */
  zone_secs: [number, number, number, number, number, number];
  hrv: HrvPoint[];
}

export type VrAttach = "left_wrist" | "right_wrist" | "hud";
export type VrSize = "small" | "medium" | "large";
export type VrHand = "left" | "right" | "both";
export type VrFadeAngle = "narrow" | "normal" | "wide";
export type VrWristSide = "outside" | "inside";
export type VrWristOffset = "near" | "normal" | "far";

export interface SteamVrConfig {
  enabled: boolean;
  /** Show the heart rate overlay in the headset. */
  overlay: boolean;
  attach: VrAttach;
  size: VrSize;
  /** Watch face on the back (outside) or inside of the wrist. */
  wrist_side: VrWristSide;
  /** How far up the forearm the watch sits. */
  wrist_offset: VrWristOffset;
  /** Percent, 20..100. */
  opacity: number;
  /** Fade a wrist overlay out unless you look at it (alerts always show). */
  fade: boolean;
  fade_angle: VrFadeAngle;
  /** Buzz the controllers when an alert fires or reminds. */
  haptics: boolean;
  haptics_hand: VrHand;
}

/** Discord Rich Presence ("Playing KittyTooth" with your heart rate). */
export interface DiscordConfig {
  enabled: boolean;
  show_zone: boolean;
  show_device: boolean;
  /** "Get KittyTooth" button linking to GitHub. */
  button: boolean;
  /** Overrides the built-in Discord application ID (digits; empty = built-in). */
  app_id: string;
}

export type DiscordState = "off" | "no_app_id" | "not_running" | "connected" | "error";

export interface DiscordStatus {
  state: DiscordState;
  /** Discord account the presence shows on. */
  user: string | null;
  message: string | null;
}

export type SteamVrState = "off" | "not_installed" | "not_running" | "connected" | "error";

export interface SteamVrStatus {
  state: SteamVrState;
  version: string | null;
  message: string | null;
}

export interface CustomMapping {
  address: string;
  metric: Metric;
  kind: ValueKind;
}

export interface OscTarget {
  id: string;
  name: string;
  host: string;
  port: number;
  enabled: boolean;
  preset: Preset;
  custom: CustomMapping[];
  use_oscquery: boolean;
  chatbox: boolean;
  range: [number, number] | null;
}

export interface ChatboxConfig {
  enabled: boolean;
  template: string;
  interval_secs: number;
  silent: boolean;
}

export interface Config {
  schema_version: number;
  device: {
    last_device: RememberedDevice | null;
    device_names: Record<string, string>;
    auto_connect: boolean;
    show_all_devices: boolean;
    stale_timeout_secs: number;
    demo_device: boolean;
  };
  source: {
    active: SourceKind;
    hyperate: { device_id: string };
    osc_input: { port: number; address: string; lan: boolean };
    fallback: { enabled: boolean; backup: SourceKind; after_secs: number };
  };
  processing: {
    smoothing: Smoothing;
    /** Estimate HRV from heart rate for avatars when the source sends no beat intervals. */
    estimate_hrv: boolean;
  };
  zones: { age: number | null; manual_max_hr: number; thresholds: [number, number, number, number, number] };
  alerts: AlertConfig;
  history: HistoryConfig;
  osc: {
    targets: OscTarget[];
    keepalive_ms: number;
    max_rate: number;
    on_disconnect: DisconnectBehavior;
    oscquery: boolean;
    /** Send VRChat only the parameters its current avatar has (once known). */
    avatar_filter: boolean;
    triggers: Trigger[];
    chatbox: ChatboxConfig;
  };
  ui: {
    theme: Theme;
    accent: string;
    start_minimized: boolean;
    close_to_tray: boolean;
    autostart: boolean;
    mini_always_on_top: boolean;
    graph_range: GraphRange;
    motion: Motion;
  };
  overlay: { enabled: boolean; port: number };
  steamvr: SteamVrConfig;
  discord: DiscordConfig;
  debug: { log_latency: boolean };
  updates: UpdateConfig;
}

export interface UpdateConfig {
  /** Check for a new version on launch and every 6 hours. Never installs by itself. */
  auto_check: boolean;
}

/** How this copy was installed: the portable exe can't replace itself. */
export type InstallKind = "installer" | "app_image" | "portable";

/** An available update (Rust: kittytooth_core::update::UpdateInfo). */
export interface UpdateInfo {
  current: string;
  version: string;
  notes: string | null;
  date: string | null;
  install_kind: InstallKind;
  /** False for portable copies: open the release page instead of installing. */
  can_install: boolean;
  release_url: string;
}

export interface UpdateProgress {
  downloaded: number;
  total: number | null;
}

export interface AppInfo {
  version: string;
  platform: string;
  overlay_url: string | null;
  overlay_error: UserError | null;
  log_dir: string;
  config_path: string;
  /** Folder holding saved sessions. */
  history_dir: string | null;
  notice: UserError | null;
  secrets: SecretStatus[];
  hyperate_builtin_key: boolean;
}

export interface InitialState {
  snapshot: Snapshot;
  config: Config;
  devices: DiscoveredDevice[];
  info: AppInfo;
  steamvr: SteamVrStatus;
  discord?: DiscordStatus;
}

export interface ConfigResult {
  config: Config;
  info: AppInfo;
}

/** Where a beat's timing came from: the sensor's beat intervals, or evenly spaced from BPM. */
export type BeatSource = "rr" | "bpm";

export interface BeatEvent {
  interval_ms: number;
  source?: BeatSource;
  test: boolean;
}

export interface BackendEvents {
  snapshot: Snapshot;
  beat: BeatEvent;
  sample: HistoryPoint;
  devices: DiscoveredDevice[];
  config: Config;
  alert: AlertEvent;
  update_progress: UpdateProgress;
  /** A saved session began, ended or was removed. */
  sessions: null;
  steamvr: SteamVrStatus;
  discord: DiscordStatus;
}
