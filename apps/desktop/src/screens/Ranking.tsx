import { useState } from "react";
import { RankingTable, difficultyOptions } from "../components/game";
import { lyricsRankingOptions } from "../components/lyrics";
import { Card, ErrorState, LoadingState, Select } from "../components/ui";
import { getLeaderboard, getSettings, listSongs, type Difficulty, type LyricsMode, type Song } from "../lib/ipc";
import { useAsync } from "../useAsync";

export function Ranking({ songId, lyricsMode }: { songId?: string; lyricsMode?: LyricsMode }) {
  const [load, reload] = useAsync(() => Promise.all([listSongs(), getSettings()]), []);
  return (
    <div className="flex flex-col gap-8">
      <h1 className="font-display text-5xl font-bold">Ranking</h1>
      {load.status === "loading" && <LoadingState />}
      {load.status === "error" && <ErrorState title="Não foi possível carregar o ranking" error={load.error} onRetry={reload} />}
      {load.status === "ready" &&
        (!load.data[0].some((s) => s.available) ? (
          <p className="text-muted">Sua biblioteca está vazia. Adicione músicas para ver rankings.</p>
        ) : (
          <Board
            songs={load.data[0].filter((s) => s.available)}
            initialSong={songId}
            initialDifficulty={load.data[1].difficulty}
            initialMode={lyricsMode ?? load.data[1].lyricsScoring ?? "off"}
          />
        ))}
    </div>
  );
}

function Board({
  songs,
  initialSong,
  initialDifficulty,
  initialMode,
}: {
  songs: Song[];
  initialSong?: string;
  initialDifficulty: Difficulty;
  initialMode: LyricsMode;
}) {
  const [songId, setSongId] = useState(initialSong ?? songs[0]?.id ?? "");
  const [difficulty, setDifficulty] = useState(initialDifficulty);
  const [mode, setMode] = useState(initialMode); // SPEC-018 R9: one ranking per lyrics mode
  const [rows, reload] = useAsync(() => getLeaderboard(songId, difficulty, mode), [songId, difficulty, mode]);
  const song = songs.find((s) => s.id === songId);
  return (
    <Card className="flex flex-col gap-6">
      <div className="grid gap-4 md:grid-cols-[2fr_1fr_1fr]">
        <Select label="Música" value={songId} onChange={(e) => setSongId(e.currentTarget.value)} options={songs.map((s) => ({ value: s.id, label: s.title }))} />
        <Select label="Dificuldade" value={difficulty} onChange={(e) => setDifficulty(e.currentTarget.value as Difficulty)} options={difficultyOptions} />
        <Select label="Pontuação" value={mode} onChange={(e) => setMode(e.currentTarget.value as LyricsMode)} options={lyricsRankingOptions} />
      </div>
      {rows.status === "loading" && <LoadingState />}
      {rows.status === "error" && <ErrorState error={rows.error} onRetry={reload} />}
      {rows.status === "ready" && <RankingTable rows={rows.data} caption={`Ranking de ${song?.title ?? "música"}`} />}
    </Card>
  );
}
