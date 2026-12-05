// SPEC-018 UI pieces shared by Ajustes, the song page, the Player, the Result and the Ranking. Presentation only.
import type { LyricsMode, LyricsResult, LyricsSource } from "../lib/ipc";
import { formatScore } from "./game";
import { Badge } from "./ui";

export const lyricsModeText: Record<LyricsMode, { label: string; hint: string }> = {
  off: { label: "Desligado", hint: "A nota olha só a afinação, como sempre." },
  gate: {
    label: "Afinação só vale com a letra certa",
    hint: "Cada nota vale os pontos da afinação vezes o quanto da letra daquela linha você cantou. Cantar “lalalá” na nota certa não pontua.",
  },
  combined: { label: "Nota combinada", hint: "70% afinação + 30% letra." },
};
/** Ranking selector (SPEC-018 R9): each mode has its own ranking. */
export const lyricsRankingOptions: { value: LyricsMode; label: string }[] = [
  { value: "off", label: "Só afinação" },
  { value: "gate", label: "Afinação com letra" },
  { value: "combined", label: "Combinada" },
];

export const lyricsSourceText: Record<LyricsSource, string> = {
  manual: "Colada ou editada por você",
  ultrastar: "Arquivo UltraStar",
  lrclib: "LRCLIB (internet)",
  captions: "Legendas do YouTube",
  auto: "Reconhecida da voz da música",
};

const percent = new Intl.NumberFormat("pt-BR", { style: "percent", maximumFractionDigits: 0 });
export const formatPercent = (ratio: number) => percent.format(ratio);

/** Lyric line time: "m:ss". */
export const lyricTime = (ms: number) => {
  const s = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
};

/** How the final score was made in this mode (SPEC-018 R6). */
export function scoreComposition(final: number, l: LyricsResult): string {
  return l.mode === "combined"
    ? `Nota combinada: 70% de ${formatScore(l.pitchScore)} (afinação) + 30% de ${formatPercent(l.ratio)} (letra) = ${formatScore(final)}.`
    : `Afinação só vale com a letra certa: ${formatScore(final)} pontos. Só pela afinação, seriam ${formatScore(l.pitchScore)}.`;
}

/** "Letra: X de Y palavras (Z%)" + the lines with the words that were missed, expandable. */
export function LyricsResultCard({ result }: { result: LyricsResult }) {
  return (
    <section aria-labelledby="lyrics-result-title" className="flex w-full max-w-3xl flex-col gap-3 rounded-lg border border-line bg-surface p-6 text-left shadow-card">
      <h2 id="lyrics-result-title" className="font-display text-2xl font-semibold">
        Letra: {result.wordsHit} de {result.wordsTotal} palavras ({formatPercent(result.ratio)})
      </h2>
      <details className="group">
        <summary className="min-h-12 cursor-pointer content-center font-medium">Ver linha por linha</summary>
        <ol className="mt-3 flex flex-col gap-2">
          {result.lines.map((l, i) => {
            // A swapped word is both a miss and an extra (scoring_engine::lyrics, QA N2): only the extras
            // net of the misses, past half the line (rounded up), cancel hits.
            const extra = Math.max(0, (l.extraWords ?? 0) - l.missed.length);
            return (
              <li key={i} className="flex flex-col gap-1 rounded-md bg-surface-2 px-4 py-2">
                <p className="flex flex-wrap items-center gap-2">
                  <span className="text-sm text-muted tabular-nums">{lyricTime(l.startMs)}</span>
                  <span className="flex-1">{l.expected}</span>
                  <Badge tone={l.wordsHit === l.wordsTotal ? "success" : l.wordsHit === 0 ? "danger" : "warning"}>
                    {l.wordsHit} de {l.wordsTotal}
                  </Badge>
                </p>
                {!l.voiced && <p className="text-sm text-muted">Você não estava cantando nesta linha.</p>}
                {l.voiced && l.recognized && <p className="text-sm text-muted">Ouvido: “{l.recognized}”</p>}
                {l.missed.length > 0 && <p className="text-sm text-warning">Faltou: {l.missed.join(", ")}</p>}
                {/* Only then "X de Y" needs explaining. An unvoiced line scores 0 anyway: its "extras" are
                    guide-vocal leakage and cost nothing. */}
                {l.voiced && extra > Math.ceil(l.wordsTotal / 2) && <p className="text-sm text-warning">Palavras a mais: {extra} (tiram pontos)</p>}
              </li>
            );
          })}
        </ol>
      </details>
    </section>
  );
}
