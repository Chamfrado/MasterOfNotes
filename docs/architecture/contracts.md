# Contratos entre módulos

**Dono deste arquivo: Agente 0.** Mudanças só via coordenador (Lei 07). Proponha alterações por mensagem ao coordenador com: motivo, diff proposto, impacto.

## 1. Mapa de propriedade de arquivos

| Caminho | Dono | Observação |
|---|---|---|
| `AGENTS.md`, `CLAUDE.md`, `README.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `LICENSE`, `docs/**`, `specs/**`, `Cargo.toml` (raiz), `package.json` (raiz), `pnpm-workspace.yaml` | Agente 0 | Outros agentes atualizam apenas a seção STATUS da própria spec. |
| `apps/desktop/src/lib/ipc.ts` | Agente 0 | Contrato TS do IPC. Tipos espelham structs Rust (`serde(rename_all="camelCase")`). |
| `apps/desktop/src-tauri/**` (exceto `performance.rs`), `.github/tauri-release.conf.json` | Agente 1 | Inclui `tauri.conf.json`, `capabilities/`, `migrations/`, `scripts/` (DLL do ONNX Runtime, avisos de licença), `Cargo.toml` do app e os módulos `src/*.rs`. |
| `apps/desktop/src-tauri/src/performance.rs`, `apps/desktop/src-tauri/src/prepare.rs` | Agente 2 | Sessão ao vivo (âncora, sync, scorer) e preparo de música (SPEC-016). Registrados no `lib.rs` pelo Agente 1. |
| `apps/desktop/src-tauri/src/queue.rs`, `apps/desktop/src-tauri/src/lan.rs`, `apps/desktop/src-tauri/src/sessions.rs` | Agente 4 | Fila, placar da noite, servidor da rede local (SPEC-016/017). Ciclo v0.2.0: cada agente adiciona só as próprias linhas no `lib.rs` (`mod`, `.manage`, `invoke_handler`) e no `Cargo.toml` do app; o coordenador resolve os conflitos no merge. |
| `crates/audio-engine/**`, `crates/scoring-engine/**`, `crates/song-analysis/**`, `tests/fixtures/references/**` | Agente 2 | |
| `apps/desktop/src/**` (exceto `lib/ipc.ts` e `**/*.e2e.*`), `apps/desktop/index.html`, `apps/desktop/vite.config.ts`, estilos, `apps/desktop/package.json` | Agente 3 | Agente 4 pede dependências de teste ao Agente 3. |
| `docs/user/**` (guia do usuário + mídia), `apps/desktop/e2e/docs/**` (scripts de captura de screenshots, GIFs e vídeos) | Agente 5 | Pode importar `e2e/fixtures.ts`/`tauri-mock.ts`/`fake-backend.ts` (só leitura; mudanças via Agente 4). Dependências JS via Agente 3. |
| `crates/game/**`, `apps/desktop/e2e/**`, `apps/desktop/playwright.config.ts`, `.github/workflows/**`, `docs/testing/evidence/**` | Agente 4 | Ciclo v0.2.0: o Agente 3 escreve o fake-backend e os E2E das telas novas (Fila, YouTube, celular). |
| **Ciclo v0.3.0 (SPEC-018/019):** `crates/speech/**` | Agente 2 | Reconhecimento de fala (SPEC-019). Também: a etapa `Lyrics` em `prepare.rs` e o comando `generate_lyrics` no `analysis.rs`. |
| **Ciclo v0.3.0:** `apps/desktop/src-tauri/src/lyrics.rs`, `apps/desktop/src-tauri/src/speech_model.rs` | Agente 1 | Letras (CRUD, LRCLIB, legendas, colar) e instalação do modelo de fala; a etapa `Lyrics` no `jobs.rs`. |
| **Ciclo v0.3.0:** `crates/scoring-engine/src/lyrics.rs`, `crates/scoring-engine/src/ultrastar.rs`, os campos novos de `ScoreResult`/`Scorer` (modo gate), `apps/desktop/src-tauri/src/performance.rs`, `apps/desktop/src-tauri/src/live.rs` | Agente 4 | Pontuação da letra, buffer de 16 kHz e fluxo do fim. O resto do `scoring-engine` segue com o Agente 2; mudança fora disso, avise-o. Cada agente adiciona só as próprias linhas no `lib.rs`/`Cargo.toml`. |
| **Ciclo v0.4.0 (SPEC-020/021):** `apps/desktop/src-tauri/src/guide.rs` (novo), `analysis.rs`, `prepare.rs` | Agente 2 | Voz guia: codificar, gravar, ler, apagar, "Preparar voz guia"; medição da sincronia. Exceções: `guide_offset_ms` no `Song`/`SONG_SELECT` do `library.rs` e o código `video_unavailable` no `yt_error` do `youtube.rs`. |
| **Ciclo v0.4.0:** `apps/desktop/src-tauri/src/jobs.rs`, `lib.rs`, `tauri.conf.json`, `capabilities/`, `settings.rs`, `db.rs` (teste da 006), `tv_window.rs` (novo) | Agente 1 | Gancho do guia no job; janela da TV e o ciclo de vida; `settings://changed`. Cada agente adiciona só os próprios comandos no `lib.rs`. |
| **Ciclo v0.4.0:** `live.rs`, `performance.rs`, `queue.rs`, `lan.rs`, `apps/desktop/src/components/NoteLane.tsx` e `LyricsLine.tsx` (novos), o módulo comum do `rollLayout`, `apps/desktop/e2e/tauri-mock.ts`, `fake-backend.ts` | Agente 4 | Voz guia → treino; eventos `queue://changed` (fim) e `lan://changed`; faixa de notas e linha da letra; fake de 2 janelas. Exceção de dono em `src/components` só para esses arquivos. |
| **Ciclo v0.4.0:** `apps/desktop/src/**` (o resto), `apps/desktop/tv.html`, `vite.config.ts`, `e2e/*.e2e.ts` novos | Agente 3 | `TvApp`, barra remota, voz guia na UI. |

## 2. APIs dos crates (Rust)

### 2.1 `audio-engine` (Agente 2)

```rust
pub struct InputDevice { pub id: String, pub name: String, pub is_default: bool, pub sample_rate: u32, pub channels: u16 }
pub fn list_input_devices() -> Result<Vec<InputDevice>, AudioError>;

/// Um frame de análise a cada HOP (10 ms). Volume NÃO influencia pitch/confiança.
pub struct AnalysisFrame {
    pub sample_index: u64,     // índice da 1ª amostra do frame no stream (monotônico)
    pub sample_rate: u32,
    pub f0_hz: Option<f32>,    // None = sem pitch detectável (silêncio, ruído, fricativa)
    pub confidence: f32,       // 0..1 (YIN: 1 - aperiodicidade)
    pub rms_dbfs: f32,
    pub voiced: bool,          // VAD: acima do noise gate E com pitch confiável
    pub clipped: bool,
}
/// Captura: análise roda em thread própria, nunca no callback de áudio. Drop = parar.
pub struct Capture;
impl Capture {
    pub fn start(device_id: Option<&str>, cfg: CaptureConfig, on_frame: impl FnMut(AnalysisFrame) + Send + 'static) -> Result<Capture, AudioError>;
}
pub struct CaptureConfig { pub noise_floor_dbfs: f32 /* do calibrate */, pub gate_margin_db: f32 } // Default: -60 / 10
/// Função pura também exposta para testes/offline: analisa um buffer mono.
pub fn analyze_buffer(samples: &[f32], sample_rate: u32, cfg: &CaptureConfig) -> Vec<AnalysisFrame>;
/// T-022-31: o mesmo caminho do callback ao vivo (lacuna do driver → marcas "sem áudio", nenhum quadro cobre a lacuna), sem cpal, para testes de ponta a ponta.
/// Pacotes = (carimbo em s desde o 1º pacote, amostras mono). Devolve os quadros e (captured, dropped) depois de cada pacote.
pub fn analyze_packets<'a>(packets: impl IntoIterator<Item = (f64, &'a [f32])>, sample_rate: u32, cfg: &CaptureConfig) -> (Vec<AnalysisFrame>, Vec<(u64, u64)>);
/// Tempo do frame = centro da janela: sample_index + window_len(sr)/2.
pub fn window_len(sample_rate: u32) -> usize;
pub fn hop_len(sample_rate: u32) -> usize;
pub const YIN_THRESHOLD, MIN_F0_HZ, MAX_F0_HZ, MIN_CONFIDENCE, CLIP_LEVEL, SILENCE_DBFS /* -120 */;
pub enum AudioError { Device(String), /* ... */ }        // thiserror, Display pt-BR
impl Capture { pub fn take_error(&self) -> Option<AudioError>; }
impl Capture { pub fn dropped_samples(&self) -> u64; /* descartadas com ring cheio + perdidas pelo driver (T-022-31, carimbo QPC do pacote); entram no missing_ratio (v4 E2) */ }
impl Capture { pub fn captured_samples(&self) -> u64; /* contador do callback (âncora); desde T-022-31 inclui o áudio que o driver perdeu (lacuna > 1 ms por 2 pacotes), então segue o tempo real */ pub fn start_raw(device_id: Option<&str>, on_samples: impl FnMut(u64, &[f32]) + Send + 'static) -> Result<Capture, AudioError>; /* sem análise; T-004-07 */ }
// Latência (T-004-07), puras:
pub struct LatencyResult { pub offset_ms: f32, pub jitter_ms: f32, pub detected: u32, pub expected: u32 }
pub fn detect_onsets(samples: &[f32], sample_rate: u32, noise_floor_dbfs: f32) -> Vec<f64 /*ms*/>;
pub fn latency_from(onsets_ms: &[f64], clicks_ms: &[f64]) -> LatencyResult; // ex.: dispositivo desconectado (Lei 13). Capture: Send.

// Calibração (funções puras sobre frames)
pub enum CalibrationIssue { Clipping, TooQuiet } // T-022-45: Noisy (piso absoluto > −40 dBFS) saiu: errava para os dois lados (T-022-42)
pub struct NoiseCalibration { pub noise_floor_dbfs: f32 /* p90 do RMS */, pub clipped_ratio: f32, pub issues: Vec<CalibrationIssue> }
pub fn calibrate_noise(frames: &[AnalysisFrame]) -> NoiseCalibration;
pub const VOICE_HEADROOM_DB: f32 = 18.0; // T-022-45: folga mínima p90(RMS da voz) − piso; abaixo, a nota cai ≥ 38 pontos (T-022-42)
pub fn check_voice(frames: &[AnalysisFrame], noise_floor_dbfs: f32) -> Vec<CalibrationIssue>; // TooQuiet se a folga < VOICE_HEADROOM_DB; Clipping como no calibrate

// Noise gate do buffer de voz do modo letra (QA v0.3.0 #8; usado pelo performance.rs): zera trechos de 10 ms abaixo de
// threshold (noise_floor + gate_margin), exceto nos GATE_HOLD_MS seguintes a um trecho acima. Em fluxo (estado entre blocos).
pub const GATE_HOLD_MS: u64 = 150;
pub struct NoiseGate;
impl NoiseGate { pub fn new(sample_rate: u32, threshold_dbfs: f32) -> Self; pub fn apply(&mut self, first: u64, block: &mut [f32]); }
```
Tipos públicos com `Serialize` em camelCase.

### 2.2 `scoring-engine` (Agente 2)

```rust
pub const ALGORITHM_VERSION: u32 = 6;          // bump a cada mudança que altere notas (v6 desde a 0.4.1: SPEC-006 "Algoritmo v6")
pub const SYNC_TOLERANCE_MS: f64 = 40.0;       // Scorer::finish busca o melhor deslocamento do bloco em ±este valor (âncora da execução)
pub const REFERENCE_FORMAT_VERSION: u32 = 1;

pub struct Note { pub start_ms: u32, pub dur_ms: u32, pub midi: f32, pub lyric: Option<String> }
pub struct MelodyReference { pub format_version: u32, pub notes: Vec<Note> } // ordenadas, sem sobreposição
pub fn parse_reference_json(json: &str) -> Result<MelodyReference, RefError>;
pub fn import_midi(bytes: &[u8], track: Option<usize>) -> Result<MelodyReference, RefError>;
pub fn midi_tracks(bytes: &[u8]) -> Result<Vec<MidiTrackInfo>, RefError>;  // para o usuário escolher a trilha vocal
pub fn to_reference_json(r: &MelodyReference) -> String;  // inverso do parse; formato de melody_references.notes_json
/// UltraStar .txt (SPEC-013): BPM/GAP/RELATIVE, : e * viram notas, F/R/G ficam fora, dueto = P1 + P3 (trechos em dupla), sílaba → lyric; UTF-8 (com/sem BOM) ou CP1252.
pub struct UltraStarInfo { pub title: Option<String>, pub artist: Option<String>, pub duet: bool }
pub fn import_ultrastar(bytes: &[u8]) -> Result<(MelodyReference, UltraStarInfo), RefError>;
pub struct MidiTrackInfo { pub index: usize, pub name: Option<String>, pub note_count: u32 }
/// Display pt-BR pronto para o usuário. import_midi(None) com várias trilhas → TrackRequired.
pub enum RefError { Json, UnknownFormat, UnsupportedVersion, Empty, ZeroDuration{..}, PitchOutOfRange{..}, Midi, SmpteUnsupported, SequentialUnsupported, NoSuchTrack, TrackRequired, UltraStarHeader(String), UltraStarLine { line, reason } }

pub enum Difficulty { Easy, Normal, Hard }   // serde: "easy" | "normal" | "hard"
pub struct VoiceFrame { pub t_ms: f64 /* tempo de música */, pub f0_hz: Option<f32>, pub confidence: f32, pub voiced: bool }
pub struct Scorer;
impl Scorer {
    pub fn new(reference: &MelodyReference, offset_ms: i32, difficulty: Difficulty) -> Self;
    pub fn push(&mut self, frame: VoiceFrame) -> Option<LiveFeedback>; // Some quando há nota ativa
    pub fn finish(self) -> ScoreResult;                                // determinístico
}
pub enum FeedbackLabel { Excellent, VeryGood, Good, NeedsWork, NotDetected }
pub struct LiveFeedback { pub t_ms: f64, pub target_midi: f32, pub sung_midi: Option<f32>, pub cents_error: Option<f32>, pub label: FeedbackLabel, pub running_score: f32 }
pub struct ScoreResult { pub score: f32 /*0..100*/, pub pitch: f32, pub rhythm: f32, pub sustain: f32, pub coverage: f32, pub notes_total: u32, pub notes_hit: u32, pub algorithm_version: u32 }
/// SPEC-006 item 9: sem referência, só métricas exploratórias (não competitivas, nunca vão para ranking).
pub struct ExploratoryMetrics { pub voiced_ratio: f32 /* 0..1 */, pub pitch_stability: f32 /* 0..1: 1 - min(1, desvio absoluto mediano em cents dentro de trechos sustentados / 100) */ }
pub fn exploratory_metrics(frames: &[VoiceFrame]) -> ExploratoryMetrics;
/// T-022-41, só exibição: um salto de ~oitava (≥ 10 st, a até 2 st de oitavas inteiras) volta para a oitava do último valor mostrado até o valor seguinte confirmar; None limpa o salto pendente.
pub struct OctaveHold; impl OctaveHold { pub fn show(&mut self, sung_midi: Option<f32>) -> Option<f32>; }
```
Tipos públicos com `Serialize` em camelCase (`FeedbackLabel`: `"veryGood"`, `"notDetected"`…).

### 2.3 `game` (Agente 4) — puro, sem I/O

```rust
// Tipos com #[serde(rename_all = "camelCase")]. Erros: thiserror.
pub enum GameMode { Solo, Party, Duel, Challenge }
pub enum RoundOrder { Manual, Shuffled }
pub struct PerformanceRecord { pub participant_id: Option<i64> /* None = Anônimo (Solo) */, pub song_id: String, pub score: f32, pub compat: CompatKey, pub created_ms: i64 }
pub struct CompatKey { pub reference_id: i64, pub reference_revision: i64, pub algorithm_version: u32, pub difficulty: String }
pub struct Standing { pub participant_id: i64, pub total: f32, pub average: f32, pub rounds: u32, pub eligible: bool, pub rank: u32 }
pub struct DuelOutcome { pub winner: Option<i64> /* None = empate */, pub margin: f32 }
pub struct LeaderboardRow { pub position: u32, pub participant_id: Option<i64>, pub score: f32, pub created_ms: i64 }
pub enum GameError { IncompatibleRecords }

/// Ordena por média entre elegíveis; desempate: total, depois id. Ignora registros sem participante.
pub fn party_standings(records: &[PerformanceRecord], min_rounds: u32) -> Vec<Standing>;
/// max(nP, nS) rodadas; rodada i = (part[i % nP], song[i % nS]). Shuffled: Fisher-Yates + splitmix64 por seed nas duas listas.
pub fn plan_rounds(participants: &[i64], songs: &[String], order: RoundOrder, seed: u64) -> Vec<(i64, String)>;
pub fn duel_outcome(a: &PerformanceRecord, b: &PerformanceRecord) -> Result<DuelOutcome, GameError>; // erro se CompatKey difere
/// Filtra pela CompatKey; o chamador já filtrou competitive=1. Empate: mais antigo primeiro. Top 50.
pub fn leaderboard(records: &[PerformanceRecord], compat: &CompatKey) -> Vec<LeaderboardRow>;
/// Placar da noite (SPEC-016 R6): melhor nota por participante, competitiva ou não; ordem: melhor nota desc,
/// depois a primeira performance mais antiga. Ignora registros sem participante. `rank` começa em 1; empate = mesmo rank.
pub struct NightScore { pub participant_id: i64, pub best: f32, pub runs: u32, pub rank: u32 }
pub fn night_scoreboard(records: &[PerformanceRecord]) -> Vec<NightScore>;
```

### 2.4 `src-tauri/src/performance.rs` (Agente 2) — sessão ao vivo, sem acesso ao banco

```rust
pub struct PerformanceConfig { pub reference: Option<(MelodyReference, i32 /*offset_ms*/)>, pub competitive: bool /* ref validated */, pub difficulty: Difficulty, pub latency_offset_ms: f64, pub device_id: Option<String>, pub capture: CaptureConfig }
pub struct MicFrame { rms_dbfs, f0_hz, confidence, voiced, clipped }   // camelCase; From<&AnalysisFrame>; reusado pelo start_mic_monitor
pub struct LiveTick { pub mic: MicFrame, pub feedback: Option<LiveFeedback> } // enviado à UI a ~30 Hz; o Scorer recebe todos os frames
// `feedback.sungMidi`: posição mostrada da nota cantada (MIDI, sem dobra de oitava), com histerese de oitava (T-022-41, `scoring_engine::OctaveHold`): um salto de ~oitava (≥ 10 semitons, a até 2 de oitavas inteiras) só aparece quando o tick seguinte o confirma; movimentos menores aparecem na hora. Só exibição: a pontuação usa a altura do Scorer, sem histerese. Os demais campos de `feedback` são os do Scorer.
pub struct LivePerformance;
impl LivePerformance {
    /// Abre o mic; frames são descartados até o 1º sync(playing=true).
    pub fn start(cfg: PerformanceConfig, on_tick: impl FnMut(LiveTick) + Send + 'static) -> Result<Self, AppError>;
    /// Âncora = (video_time, contador de amostras do CALLBACK). Resync se deriva > 40 ms; pausa descarta; seek → competitive=false + Scorer::skip.
    pub fn sync(&self, video_time_s: f64, playing: bool, seeked: bool);
    pub fn take_error(&self) -> Option<AppError>;   // mic desconectado
    pub fn finish(self) -> PerformanceSummary;      // drop = abort
}
pub struct PerformanceSummary { pub competitive: bool, pub reason: Option<String> /* pt-BR, por que virou treino (v3) */, pub played_ms: u64, pub result: Option<ScoreResult>, pub exploratory: Option<ExploratoryMetrics>, pub capture: CaptureStats }
// CaptureStats → performances.capture_json: deviceId, sampleRate, noiseFloorDbfs, gateMarginDb, latencyOffsetMs, clippedRatio, missingRatio (0..1; > 0,05 ⇒ treino, v3 N2), leakSuspected (só indicativo)
```

Os commands (Agente 1) carregam a referência ativa e as configurações, criam `PerformanceConfig`, guardam `Mutex<Option<LivePerformance>>` no `AppState`, repassam `LiveTick` ao `Channel` e, no `finish`, decidem a persistência: `competitive` final = `summary.competitive && played_ms ≥ 50% de duration_ms` (SPEC-007 R2). Também calculam os recordes.
**Checagem de vazamento (T-004-06, SPEC-006 A2):** `start_performance` com `leakCheck: true` roda uma performance curta com o usuário calado. Nada é persistido em `performances`. `PerformanceConfig` ganha `leak_check: bool`, e `PerformanceSummary` ganha `leak: Option<LeakVerdict { passed, guide_score }>`, onde `guide_score` é a componente de pitch P medida nas notas tocadas. O limiar de `passed` é definido pelo Agente 2 com evidência e documentado na SPEC-004. O command grava `settings.leakCheck = { deviceId, videoVolume, passed, atMs }`. A partir daí, `competitive` também exige `leakCheck.passed && leakCheck.deviceId == inputDeviceId && videoVolume ≤ leakCheck.videoVolume + 0,05`; senão é treino, com `reason` em pt-BR sugerindo fones ou o teste.
`LeakVerdict { passed, guide_score, reason: Option<String> }`: limiar `guide_score ≤ 0,05`, com ≥ 8 s e ≥ 3 notas inteiras (evidência na SPEC-004 R9).
**Sonda de latência (T-004-07):** `PerformanceConfig.latency_probe: Option<Vec<f64>>` (instantes dos cliques em tempo de vídeo). É exclusiva com `leak_check` e exige `latency_offset_ms = 0`; se não, `invalid_input`. Usa `Capture::start_raw` (sem LiveTick) e guarda as amostras só a partir do 1º `sync(playing=true)`. `PerformanceSummary.latency: Option<LatencyVerdict { LatencyResult (flatten), passed, reason }>`. offset = mediana(onset_t_song − click_t), com o histórico de âncoras. Falha se detected < expected/2, se o offset sair de ±500 ms, se houver seek ou se forem < 4 cliques. Se `passed`, o command grava `settings.latencyOffsetMs = round(offset)`. A UI toca a trilha de cliques (WAV gerado em JS, 8 × 750 ms, 1º clique ≥ 500 ms) pelo mesmo pipeline de mídia do vídeo.
**Gravação de referência cantada (ADR-0004 frente A, T-005-07):** `PerformanceConfig.reference_capture: bool` (exclusivo com `leak_check` e `latency_probe`; sem referência; nunca competitivo; nada em `performances`). `PerformanceSummary.captured_notes: Option<Vec<Note>>`, produzido por `scoring_engine::segment_notes(frames: &[VoiceFrame]) -> Vec<Note>` (segmentação em notas: onset, duração e altura; parâmetros e quantização definidos pelo Agente 2 com evidência). O command grava as notas como nova referência ativa (`source = 'manual'`, `status = 'experimental'`, desativando a anterior, como no import) e devolve `outcome.capturedReference`. Com menos de 3 notas, nada é gravado e vem `reason` em pt-BR. **O áudio nunca é gravado**, só as notas.
`scoring-engine` ganha `Scorer::skip(from_ms, to_ms)`: exclui da agregação as notas que começam no trecho pulado (só em treino; não altera `ALGORITHM_VERSION`).

### 2.5 `song-analysis` (Agente 2) — referência automática e alinhamento (SPEC-012)

```rust
pub struct KnownModel { pub id: &'static str /* sha256 hex */, pub name: &'static str, pub file_name: &'static str, pub size_bytes: u64, pub page_url: &'static str /* página do projeto: créditos/termos */, pub source_url: &'static str /* arquivo */, pub license: &'static str /* resumo pt-BR */, pub sample_rate: u32 }
pub fn known_models() -> &'static [KnownModel];
pub fn sha256_file(path: &Path) -> std::io::Result<String>;

pub struct Separator;   // carrega um modelo conhecido; roda em trechos (overlap-add)
impl Separator {
    pub fn load(model_path: &Path, model: &KnownModel) -> Result<Self, AnalysisError>;
    /// Voz separada, mono, mesma taxa da entrada. `progress` 0..1; `cancel` interrompe (Err(Cancelled)).
    pub fn vocals(&mut self, mono: &[f32], sample_rate: u32, progress: &mut dyn FnMut(f32), cancel: &AtomicBool) -> Result<Vec<f32>, AnalysisError>;
}
/// Nível da voz separada em relação à mistura (dB). Abaixo do limiar ⇒ "sem voz".
pub fn voice_level_db(vocals: &[f32], mix: &[f32]) -> f32;
pub const NO_VOICE_DB: f32; // limiar decidido com evidência
/// analyze_buffer + segment_notes sobre a voz separada.
pub fn transcribe(vocals: &[f32], sample_rate: u32) -> Vec<Note>;
pub struct AlignResult { pub offset_ms: i32, pub confidence: f32 /* 0..1 */ }
/// Busca exaustiva de defasagem (±15 s) em croma entre as notas (sintetizadas) e a mistura; offset a somar ao atual. Com confiança < 0,5 devolve offset 0 (manter o atual): sem melodia no áudio o pico é arbitrário (evidence/offset-alignment.md). A UI não mostra prévia nem "Aplicar" nesse caso.
pub fn align_offset_ms(notes: &[Note], mix: &[f32], sample_rate: u32) -> AlignResult;
pub enum AnalysisError { Runtime(String) /* ONNX Runtime ausente */, Model(String) /* modelo não abre, desconhecido ou formato inesperado */, Inference(String) /* falha ao rodar */, Input(String) /* ex.: taxa ≠ 44,1 kHz */, Cancelled }  // Display pt-BR só para o log
```

Settings: `separationModel: { id, name, acceptedMs } | null` (somente leitura via `update_settings`; muda pelos commands de modelo). Modelo em `app_data_dir/models/<id>.onnx`.
Áudio do vídeo: decodificado na WebView (`decodeAudioData` + `OfflineAudioContext` → mono 44,1 kHz) e enviado como bytes f32 little-endian por IPC **raw** (`upload_song_audio`, cabeçalho `song-id`); o Rust guarda **um** item em memória (token) e **nunca** grava áudio em disco, com uma exceção desde a v0.4.0: a **voz separada da música** vira a voz guia (§2.11, ADR-0008). O áudio do microfone nunca é gravado.
Referência gerada: `source = 'extracted'`, `status = 'experimental'`, ativa (a anterior vai para o histórico), como no import.
**Erros (AppError.code) da SPEC-012:** `terms_not_accepted`, `model_unknown` (SHA-256 fora da lista), `model_not_installed`, `audio_invalid` (bytes vazios, não múltiplos de 4 ou > 20 min), `audio_token_invalid` (token velho ou de outra música), `busy` (já há uma geração), **`cancelled`** (o usuário cancelou: a promessa de `generate_reference` **rejeita** com esse código, sem salvar nada), `not_found` (inclui alinhar com uma referência inexistente), `analysis_failed` (Runtime/Model/Inference/Input: texto do app por variante, com a saída; o detalhe vai só para o log, T-022-14). "Sem voz" **não** é erro: é `AutoReferenceOutcome { reference: null, reason }`.

**Adições v0.2.0 (SPEC-016, Agente 2):**
```rust
impl Separator {
    /// Como `load`, limitando as threads do ONNX (preparo em segundo plano: no máximo metade dos núcleos).
    pub fn load_with_threads(model_path: &Path, model: &KnownModel, intra_threads: usize) -> Result<Self, AnalysisError>;
}
/// Instrumental estéreo: L − v e R − v (voz estimada no centro), mesmo tamanho da entrada; sem clipping (|x| ≤ 1).
pub fn instrumental(left: &[f32], right: &[f32], vocals: &[f32]) -> (Vec<f32>, Vec<f32>);
/// Áudio × áudio (croma × croma), mesma busca de ±15 s do align_offset_ms; offset de `reference` dentro de `target`.
/// Similaridade média no pico < 0,5 (outro tom, outro arranjo) limita a confiança a 0,3.
pub fn align_audio_ms(reference: &[f32], target: &[f32], sample_rate: u32) -> AlignResult;
```

### 2.6 `src-tauri`: ferramentas e YouTube (Agente 1, SPEC-015)

```rust
// tools.rs
pub struct Tools { pub yt_dlp: PathBuf, pub ffmpeg: PathBuf }
pub fn installed(app: &AppHandle) -> AppResult<Tools>;   // Err tools_not_installed
/// ffmpeg → f32le estéreo 44,1 kHz por pipe (nada gravado). Err analysis_failed/cancelled.
pub fn decode_stereo_44k(tools: &Tools, media: &Path, cancel: &AtomicBool) -> AppResult<(Vec<f32>, Vec<f32>)>;
/// Copia o vídeo de `video` e troca o áudio por L/R (AAC) em `out`.
pub fn remux_audio(tools: &Tools, video: &Path, left: &[f32], right: &[f32], out: &Path) -> AppResult<()>;
// youtube.rs
pub fn normalize_url(input: &str) -> AppResult<String>;   // SPEC-015 R4; Err invalid_input
pub fn looks_karaoke(title: &str) -> bool;
pub fn search(tools: &Tools, query: &str, limit: usize) -> AppResult<Vec<YoutubeResult>>;
pub struct VideoMeta { pub video_id: String, pub title: String, pub artist: Option<String>, pub duration_s: Option<f64> }
pub fn download_video(tools: &Tools, url: &str, dir: &Path, progress: &mut dyn FnMut(f32), cancel: &AtomicBool) -> AppResult<(PathBuf, VideoMeta)>;
pub fn download_audio(tools: &Tools, url: &str, dir: &Path, progress: &mut dyn FnMut(f32), cancel: &AtomicBool) -> AppResult<PathBuf>;
/// Move o arquivo para <biblioteca>/YouTube/<nome saneado>, faz o upsert (id blake3) com source_url. Idempotente com o watcher.
pub fn add_to_library(conn: &mut Connection, library_root: &Path, file: &Path, meta: &VideoMeta, source_url: &str) -> AppResult<Song>;
```
Códigos de erro: `tools_not_installed`, `terms_not_accepted`, `tool_checksum_mismatch`, `download_failed` (mensagem sugere "Atualizar yt-dlp" quando cabe), `no_library_folder`, `invalid_input`, `cancelled`.

### 2.7 `src-tauri/src/prepare.rs` (Agente 2, SPEC-016) — só PCM em memória, sem rede e sem banco

```rust
#[serde(rename_all = "camelCase")] pub enum JobStage { Download, Decode, Separate, Transcribe, Align, Remux }
pub enum Prepared {
    Voice { notes: Vec<Note>, voice_level_db: f32, left: Vec<f32>, right: Vec<f32> /* instrumental 44,1 kHz */ },
    NoVoice { voice_level_db: f32 },
}
/// Separa a mistura estéreo (44,1 kHz): voz → notas + instrumental; abaixo de NO_VOICE_DB → NoVoice.
pub fn prepare_song(model_path: &Path, model: &KnownModel, left: &[f32], right: &[f32], progress: &mut dyn FnMut(JobStage, f32), cancel: &AtomicBool) -> Result<Prepared, AnalysisError>;
pub struct ClipReference { pub notes: Vec<Note>, pub offset_ms: i32, pub confidence: f32, pub voice_level_db: f32 }
/// Referência de um karaokê a partir do áudio do clipe oficial (mono 44,1 kHz). None = clipe sem voz.
/// As notas ficam no tempo do clipe; offset_ms vem de align_audio_ms(clipe − voz, karaokê), ou seja, acompanhamento × acompanhamento.
pub fn reference_from_clip(model_path: &Path, model: &KnownModel, clip_mono: &[f32], karaoke_mono: &[f32], progress: &mut dyn FnMut(JobStage, f32), cancel: &AtomicBool) -> Result<Option<ClipReference>, AnalysisError>;
```
O limiar de confiança 0,5 e o mínimo de notas ficam no `jobs.rs` (usa `analysis::store_generated` + `reference::set_offset`).

### 2.8 `src-tauri`: jobs (Agente 1) e fila (Agente 4), SPEC-016

```rust
// jobs.rs — worker único em thread de fundo; usa a trava de análise do AnalysisState (um preparo/geração por vez)
pub fn create_job(conn: &Connection, source_url: &str /* normalizada */, title: &str, original_url: Option<&str>) -> AppResult<SongJob>; // existente → devolve
pub fn get_job(conn: &Connection, id: i64) -> AppResult<SongJob>;
pub fn choose_original(conn: &Connection, id: i64, url: &str) -> AppResult<SongJob>;   // volta para waiting
pub fn suggest_original_clips(tools: &Tools, title: &str) -> AppResult<Vec<YoutubeResult>>;
pub fn wake(app: &AppHandle);   // acorda o worker (novo job, escolha de clipe, retry)
// queue.rs
pub fn queue_state(conn: &Connection) -> AppResult<QueueState>;   // cria a sessão 'queue' ativa se não houver
pub fn add(app: &AppHandle, conn: &mut Connection, args: AddToQueue) -> AppResult<QueueState>; // valida nome/limite; link → jobs::create_job + wake
```
Os dois emitem `queue://changed` a cada mudança. O `lan.rs` usa só estas funções e as de `youtube.rs`.

### 2.9 Letras e pontuação pela letra (SPEC-018, ADR-0007)

```rust
// scoring-engine::lyrics (Agente 4) — puro, determinístico
pub const LYRICS_ALGORITHM_VERSION: u32 = 1;
pub struct LyricLine { pub start_ms: u32, pub end_ms: u32, pub text: String }
pub struct Segment { pub start_ms: u32, pub end_ms: u32, pub text: String }   // saída do reconhecedor, em tempo da música
pub fn normalize(text: &str) -> Vec<String>;   // minúsculas, sem acentos, só letras/dígitos
/// `voiced(t0, t1)` = fração de quadros vozeados do cantor no trecho. Linha com < 0,3 vale 0.
/// Um alinhamento global (LCS) esperadas × reconhecidas em ordem de tempo; cada palavra reconhecida acerta uma vez, só dentro da janela ±1 s da linha;
/// extras acima de ceil(0,5 × palavras da linha) cancelam acertos. Voz ativa da linha medida da 1ª à última nota dela (QA v0.3.0).
pub fn score_lyrics(lines: &[LyricLine], recognized: &[Segment], notes: &[NoteScore], voiced: &dyn Fn(u32, u32) -> f32) -> LyricsScore; // ratio, palavras, por linha
/// Só os segmentos que tocam alguma linha ±1 s: é o que vai para metrics_json.transcript (Lei 14) e basta para recalcular (Lei 12).
pub fn scored_segments(lines: &[LyricLine], recognized: &[Segment]) -> Vec<Segment>;
pub enum LyricsMode { Off, Gate, Combined }    // serde: "off" | "gate" | "combined"
/// Combined: 0,7 × pitch + 0,3 × 100 × ratio. Gate: precisa de ScoreResult.notes (pontos por nota) × ratio da linha da nota.
pub fn final_score(mode: LyricsMode, pitch: &ScoreResult, lyrics: &LyricsScore, lines: &[LyricLine]) -> f32;
```
- `ScoreResult` ganha `notes: Vec<NoteScore { start_ms, dur_ms, points /* 0..1 */ }>` (`#[serde(default)]`, sem mudar a nota de afinação nem `ALGORITHM_VERSION`) e `lyrics: Option<LyricsResult>` (forma do `ipc.ts`). Com `lyrics`, `score` é a nota final do modo, e `lyrics.pitchScore` a de afinação.
- `game::CompatKey` ganha `lyrics_mode: String` (`"off"` por padrão) e `lyrics: Option<(i64 /*lyrics_id*/, i64 /*revision*/, u32 /*LYRICS_ALGORITHM_VERSION*/)>`. Execução com letra só é competitiva com referência **e** letra `validated`.
- `lyrics.rs` (Agente 1): `active(conn, song_id) -> AppResult<Option<SongLyrics>>`; `store(conn, song_id, source, language, lines, status, offset_confidence, source_ref) -> AppResult<SongLyrics>` (ativa pela prioridade manual > ultrastar > lrclib > captions > auto; nunca rebaixa uma manual); `parse_lrc`, `parse_vtt`, `fit_offset(lines, notes) -> (i32, f32)` puras e testadas.
- Fluxo do fim (`live.rs`/`performance.rs`): com o modo em vigor, a captura usa `audio_engine::Capture::start_tapped(device, cfg, on_block(sr, &[f32]), on_frame)` (bloco cru na thread `mic-analysis`, nunca no callback) e reamostra para 16 kHz (`speech::Resampler16k`) e acumula em memória (≤ 20 min). `finish_performance` calcula a afinação, roda `speech::Recognizer::transcribe` com `onLyricsProgress`, descarta o buffer e grava (`lyrics_mode`, `lyrics_id`, `lyrics_revision`, `lyrics_algorithm_version`; transcrição e `speechModelId` em `metrics_json`). Falha/cancelamento → grava `lyrics_mode = 'off'` + `lyricsReason`. **Nunca** grava áudio.
- Rede: LRCLIB só com `settings.lyricsOnline = true` (senão `lyrics_online_off`); só título, artista e duração; HTTPS pelo `http_client`, timeout 15 s, resposta ≤ 512 KB.
- Erros (AppError.code): `lyrics_online_off`, `lyrics_not_found` (só quando a UI pediu e não há nada; `findLyrics`/`fetchCaptions` devolvem `null` no caso normal), `speech_model_not_installed`, `not_found`, `invalid_input`, `download_failed`, `cancelled`, `busy`, `analysis_failed`.

### 2.10 `crates/speech` (Agente 2, SPEC-019) — sem rede e sem banco

```rust
pub struct KnownSpeechModel { pub id: &'static str /* sha256 hex do pacote */, pub name: &'static str, pub files: &'static [(&'static str /*nome*/, &'static str /*url*/, u64 /*bytes*/, &'static str /*sha256*/)], pub page_url: &'static str, pub license: &'static str, pub languages: &'static [&'static str] }
pub fn known_speech_models() -> &'static [KnownSpeechModel];
/// 44,1/48 kHz → 16 kHz, mono; FIR passa-baixa em fluxo (histórico entre blocos, sem emenda). O live.rs usa no on_block do Capture::start_tapped.
pub struct Resampler16k;
impl Resampler16k { pub fn new(sample_rate: u32) -> Self; pub fn push(&mut self, block: &[f32], out: &mut Vec<f32>); }
pub fn resample_to_16k(samples: &[f32], sample_rate: u32) -> Vec<f32>;   // atalho: new + push
pub struct Segment { pub start_ms: u32, pub end_ms: u32, pub text: String }   // ms a partir do início do buffer; o live.rs converte para scoring_engine::lyrics::Segment (tempo da música)
pub struct Transcript { pub language: String, pub segments: Vec<Segment> }
pub struct Recognizer;
impl Recognizer {
    pub fn load(dir: &Path, model: &KnownSpeechModel, intra_threads: usize) -> Result<Self, SpeechError>; // spinning off
    pub fn transcribe(&mut self, pcm16k: &[f32], language: Option<&str>, progress: &mut dyn FnMut(f32), cancel: &AtomicBool) -> Result<Transcript, SpeechError>;
}
pub enum SpeechError { Model(String), Input(String), Cancelled }   // Display pt-BR
```
- Modelo em `app_data_dir/models/speech/<id>/`; `settings.speechModel: { id, name, acceptedMs } | null` (somente leitura via `update_settings`). Instalação (`speech_model.rs`, Agente 1) no padrão do `tools.rs`: aceite, HTTPS, tamanho + SHA-256 de cada arquivo, troca atômica.
- Nunca usar a letra esperada como prompt do reconhecedor.
- `transcribe(.., language: None, ..)` detecta o idioma só entre os `languages` do pacote (hoje pt, en), na janela onde a voz começa (1º segundo a −20 dB do mais alto e acima de −50 dBFS). Um idioma explícito (o da letra) pode ser qualquer um. Avanço mínimo de 1 s por janela (QA v0.3.0 #4, #15).
- Trocar o modelo de fala (outra entrada em `known_speech_models()`) = subir `LYRICS_ALGORITHM_VERSION`, para não misturar rankings de reconhecedores diferentes (QA v0.3.0 #17).
- `pub fn collapse_segment_loops<S>(segments: Vec<S>, text: impl Fn(&S) -> &str) -> Vec<S>`: colapsa laços entre segmentos (E2E A1). Um bloco de 1–4 segmentos consecutivos repetido 3+ vezes fica só com a 1ª cópia; um bloco de mais de um segmento só conta se somar ≤ 4 palavras. Uso exclusivo da letra gerada da voz (`lyrics::recognize_and_store`). `Recognizer::transcribe` não colapsa: a nota do cantor recebe todos os segmentos, para um refrão repetido de verdade não perder linhas.
- `JobStage` ganha `Lyrics` (serde `"lyrics"`), entre `Transcribe` e `Align`.

### 2.11 Voz guia (SPEC-020, ADR-0008) — `guide.rs` (Agente 2)
```rust
// app_data/guides/<song_id>.m4a: AAC mono a 96 kbps, codificado pelo ffmpeg (tools.rs). Gravação atômica (.tmp → rename), depois songs.guide_offset_ms.
pub fn save(app: &AppHandle, song_id: &str, vocals_44k: &[f32], offset_ms: i32) -> AppResult<()>; // sem &Connection: o ffmpeg leva segundos; a trava do banco só no UPDATE final // offset: tempo do vídeo da amostra 0 (sem compensação: o WebView descarta o priming do AAC, medido na T-020-02)
```
- Comandos: `get_guide_vocal(songId) -> tauri::ipc::Response` (bytes), `prepare_guide_vocal(songId, audioToken | null, onProgress)`, `delete_guide_vocal`, `get_guide_vocal_usage`, `delete_all_guide_vocals`. Erros em `ipc.ts`.
- Ganchos (falha ao gravar = log, nunca derruba a referência ou a letra): `analysis.rs` (`generate_reference`, `generate_lyrics`; só músicas da biblioteca sem voz guia, porque o arquivo de uma música do YouTube costuma ser o instrumental), `jobs.rs` (os dois caminhos do YouTube; `ClipReference` carrega a voz, com offset = o do clipe).
- `sync_performance(.., guide)`: a 1ª chamada com `true` → `competitive = false`, motivo "Voz guia ligada: esta vez é treino." (entre a busca e o áudio faltando), e a análise da letra é pulada.

## 3. Esquema SQLite (migrações 001 a 006)

Dono da implementação: Agente 1 (`src-tauri/migrations/`). Mudanças de esquema = nova migração, nunca editar migração já integrada. A migração 004 (fila e YouTube) foi escrita pelo coordenador na Fase 0 da v0.2.0: [004_youtube_queue.sql](../../apps/desktop/src-tauri/migrations/004_youtube_queue.sql).

```sql
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);           -- value = JSON
CREATE TABLE songs (
  id TEXT PRIMARY KEY,               -- content id: blake3(size ‖ primeiros 64KiB ‖ últimos 64KiB), 32 primeiros caracteres hex (128 bits)
  path TEXT NOT NULL UNIQUE,
  file_name TEXT NOT NULL,
  title TEXT NOT NULL,               -- inicial = nome do arquivo sem extensão
  artist TEXT,
  extension TEXT NOT NULL,
  size_bytes INTEGER NOT NULL,
  modified_ms INTEGER NOT NULL,
  duration_ms INTEGER,               -- preenchido pela UI em loadedmetadata
  playable TEXT NOT NULL DEFAULT 'unknown' CHECK (playable IN ('unknown','yes','no')),
  available INTEGER NOT NULL DEFAULT 1,  -- 0 = arquivo sumiu; linha mantida (histórico)
  added_ms INTEGER NOT NULL,
  updated_ms INTEGER NOT NULL
);
CREATE TABLE melody_references (
  id INTEGER PRIMARY KEY,
  song_id TEXT NOT NULL REFERENCES songs(id),
  source TEXT NOT NULL CHECK (source IN ('midi','json','manual','extracted','ultrastar')),  -- 'ultrastar' desde a migração 002 (backup .bak-v1 antes)
  format_version INTEGER NOT NULL,
  revision INTEGER NOT NULL DEFAULT 1,  -- +1 a cada mudança de notas ou offset
  status TEXT NOT NULL CHECK (status IN ('processing','experimental','validated','invalid')),
  offset_ms INTEGER NOT NULL DEFAULT 0,
  notes_json TEXT NOT NULL,
  active INTEGER NOT NULL DEFAULT 1,    -- no máximo 1 ativa por música
  created_ms INTEGER NOT NULL,
  updated_ms INTEGER NOT NULL,
  voice_level_db REAL                   -- migração 003: nível da voz (dB) da referência 'extracted'; NULL nas demais
);
CREATE UNIQUE INDEX one_active_reference ON melody_references(song_id) WHERE active = 1;
CREATE TABLE participants (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE, created_ms INTEGER NOT NULL);
CREATE TABLE game_sessions (
  id INTEGER PRIMARY KEY,
  mode TEXT NOT NULL CHECK (mode IN ('solo','party','duel','challenge')),
  name TEXT,
  status TEXT NOT NULL CHECK (status IN ('active','completed','abandoned')),
  config_json TEXT NOT NULL DEFAULT '{}',   -- minRounds, targetScore, difficulty, seed
  started_ms INTEGER NOT NULL,
  completed_ms INTEGER
);
CREATE TABLE rounds (
  id INTEGER PRIMARY KEY,
  session_id INTEGER NOT NULL REFERENCES game_sessions(id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  song_id TEXT NOT NULL REFERENCES songs(id),
  participant_id INTEGER REFERENCES participants(id),
  status TEXT NOT NULL CHECK (status IN ('pending','completed','skipped')),
  UNIQUE (session_id, position)
);
CREATE TABLE performances (
  id INTEGER PRIMARY KEY,
  round_id INTEGER REFERENCES rounds(id),
  song_id TEXT NOT NULL REFERENCES songs(id),
  participant_id INTEGER REFERENCES participants(id),
  reference_id INTEGER REFERENCES melody_references(id),
  reference_revision INTEGER,
  algorithm_version INTEGER NOT NULL,
  difficulty TEXT NOT NULL,
  competitive INTEGER NOT NULL,       -- 1 só se referência validated e sem seek
  score REAL NOT NULL,
  metrics_json TEXT NOT NULL,         -- ScoreResult completo
  capture_json TEXT NOT NULL,         -- dispositivo, noise floor, latency, clipping %
  created_ms INTEGER NOT NULL
);
CREATE INDEX perf_leaderboard ON performances(song_id, reference_id, reference_revision, algorithm_version, difficulty, score DESC) WHERE competitive = 1;
```

**Migração 004 (v0.2.0):**
- `songs` ganha `source_url TEXT` (único quando não nulo) e `reference_source_url TEXT`;
- `game_sessions.mode` aceita `'queue'`;
- tabelas novas `song_jobs` e `queue_items`, como no arquivo. Status no banco em snake_case (`needs_original`, `no_reference`); no IPC em camelCase (`needsOriginal`, `noReference`).

**Migração 005 (v0.3.0, coordenador, backup `.bak-v4`):** [005_lyrics.sql](../../apps/desktop/src-tauri/migrations/005_lyrics.sql).
- tabela nova `song_lyrics` (fonte, idioma, `lines_json` em tempo da música, status, revisão, uma ativa por música, `offset_confidence`, `source_ref`);
- `performances` ganha `lyrics_mode` (`'off'` nas linhas antigas), `lyrics_id`, `lyrics_revision`, `lyrics_algorithm_version`;
- `perf_leaderboard` recriado com `lyrics_mode`.

**Migração 006 (v0.4.0, coordenador, backup `.bak-v5`):** [006_guide_vocal.sql](../../apps/desktop/src-tauri/migrations/006_guide_vocal.sql): `songs` ganha `guide_offset_ms INTEGER` (NULL = sem voz guia). O arquivo sai do id da música, sem coluna de caminho.

Áudio do microfone **nunca** é persistido (Lei 14).

## 4. IPC (Tauri commands e eventos)

Fonte de verdade: [`apps/desktop/src/lib/ipc.ts`](../../apps/desktop/src/lib/ipc.ts). Todos os comandos retornam `Result<T, AppError>` em Rust; `AppError` serializa como `{ code: string, message: string }`, mensagem em pt-BR pronta para o usuário.
- Regra das mensagens (T-022-14): o erro técnico vai para o log; a tela recebe o texto do app e o que fazer. Códigos comuns: `disk_full` (SQLite `DiskFull` ou `StorageFull`: "O disco está cheio…"), `db_corrupt` (o banco não abre; nada é apagado e a mensagem aponta a cópia `bak-vN`), `song_file_missing` (`update_song` não marca "incompatível" um arquivo que sumiu, ex.: disco externo), `io`, `database`, `internal`. `app_data_dir()` falhou → `error::data_dir_err` (um texto só).

Regras:
- Nome do comando Rust = nome snake_case da função em `ipc.ts`.
- Structs com `#[serde(rename_all = "camelCase")]`.
- Streams de alta frequência usam `tauri::ipc::Channel<T>`, não eventos globais.
- Eventos globais: `library://changed` (payload `LibraryChange`); `audio://error` (payload `AppError`): emitido quando o dispositivo falha durante o medidor ou a performance; o stream já está parado. `queue://changed` (sem payload, a UI busca de novo): jobs ou fila mudaram (SPEC-016). `lyrics://changed` (payload: `songId`): a letra de uma música mudou (job, busca, edição) (SPEC-018).
- **v0.4.0 (SPEC-021):**
  - `queue://changed` também depois do `finish_performance` (a fila marca o item feito sem esperar o próximo `get_queue`);
  - `lan://changed` (payload `LanInfo | null`) no start/stop/regenerar;
  - `settings://changed` (payload `AppSettings`) depois de `update_settings` e de toda gravação interna de ajustes;
  - `tv://closed` (sem payload): a janela `tv` fechou, e a execução em andamento foi abortada.
- **Entre janelas (UI ↔ UI, `emitTo`, sem Rust):** `tv://command` (main → tv, `TvCommand`) e `tv://status` (tv → main, `TvStatus`, ~4 Hz; em `between`, `countdownS` ≠ null = a TV vai começar o próximo da fila sozinha, e o notebook trata como ocupado). Os ticks ao vivo continuam por `Channel`, só na janela que chamou `start_performance` (a TV, quando aberta).
- **Dono da execução (QA v0.4.0 Q1/Q2):** a execução ao vivo pertence à WebView que chamou `start_performance` (o label vem do `Webview` que o Tauri injeta; o IPC não muda para o JS).
  - `start_performance` de outra janela, com a vaga ocupada → `busy` ("A outra tela está usando o microfone."). A execução existente não é tocada.
  - `sync_performance`, `finish_performance` e `abort_performance` de outra janela → `no_performance`, e nada muda.
  - A mesma janela continua substituindo a própria execução esquecida.
  - A TV destruída aborta só a execução (e a análise da letra) da TV: `live::abort_owned_by(app, "tv")`.
- ACL por janela (T-022-03): o `build.rs` lê o `generate_handler!` e gera o conjunto de permissões da janela `main`; um command novo entra nela sozinho. A janela `tv` (`tv.html`, `capabilities/tv.json`) só tem `core:event:default`, `core:window:allow-set-fullscreen` e os `allow-<command>` que a TV usa: se a TV precisar de um command novo, acrescente `allow-<nome>` lá. Ajustes que a TV pode gravar ficam em `TV_SETTINGS` (`tv_window.rs`); o resto volta `invalid_setting`.
- **v0.4.1 (SPEC-022 T-022-30):** `set_reference_notes(referenceId, notes: RefNote[]) → MelodyReference` (`reference.rs`, Agente 1; UI do Agente 3). Troca as notas de uma referência depois de uma edição manual (ex.: apagar um trecho com notas falsas da separação). Mesmas regras do `set_reference_offset`: `revision + 1`, `status` volta a `experimental`; `offsetMs`, `source` e `voiceLevelDb` não mudam; nunca mexe na letra nem na voz guia (`guide_offset_ms`). Notas em tempo da referência (antes do `offsetMs`), ordenadas por `startMs`. Validação = a mesma do import de JSON (`parse_reference_json`: ordem, sem sobreposição, faixa de altura), mais o mínimo de 3 notas da geração. Erros: `not_found`; `invalid_reference` (pt-BR, ex.: "A referência precisa de pelo menos 3 notas."). A janela `tv` não recebe o comando.
- **v0.4.1 (SPEC-022 T-022-45):** `check_voice(deviceId: string | null, seconds: number) → CalibrationIssue[]`: grava `seconds` (3–10) com o usuário cantando, compara com o `noiseFloorDbfs` salvo e não grava nada; sem calibração salva usa o padrão −60. Erros: `invalid_input` (duração), `audio_device` (sem áudio, dispositivo). A janela da TV não tem acesso. O `calibrate_noise` não devolve mais `noisy`.

## 5. API HTTP da rede local (SPEC-017, ADR-0006) — `lan.rs` (Agente 4) ↔ `mobile.html` (Agente 3)

Toda rota `/api/*` exige `Authorization: Bearer <token>` e origem de IP privado. Respostas JSON em camelCase; erro = `{ code, message }` (pt-BR), como o `AppError`.

| Método e rota | Corpo | Resposta |
|---|---|---|
| `GET /` | — | `mobile.html` (sem token: a página lê `?t=`) |
| `GET /assets/<arquivo>` | — | arquivo do bundle |
| `GET /api/state` | — | `QueueState & { youtubeAvailable: boolean }` |
| `GET /api/library?q=` | — | `{ id, title, artist, referenceStatus }[]` (até 50, busca local) |
| `GET /api/search?q=` | — | `YoutubeResult[]` |
| `GET /api/jobs/<id>/suggestions` | — | `YoutubeResult[]` (clipe oficial) |
| `POST /api/queue` | `AddToQueue` | `201 QueueState` |
| `POST /api/jobs/<id>/original` | `{ url }` | `SongJob` |

Códigos de erro: 400 entrada inválida, 401 `unauthorized`, 403 `forbidden` (origem), 404, 409 `busy` (escolher o clipe de um job em preparo), 411 (POST sem `Content-Length`), 413 `too_large` (corpo > 4 KB), 431 (cabeçalho > 8 KB ou > 32 campos), 429 `rate_limited`, 503 `tools_not_installed` (busca e sugestões). `Transfer-Encoding` → 400. Um pedido por conexão (`Connection: close`), 5 s para ler o pedido, até 16 conexões simultâneas, no máximo 4 por IP.
Limites por IP e minuto: 20 adições (escolher clipe também conta) e 10 buscas no YouTube (sugestões também contam). `GET /api/library` com `q` vazio lista as 50 primeiras músicas; as sugestões só valem para jobs de itens da fila ativa.
