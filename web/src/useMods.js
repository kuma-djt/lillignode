import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { layoutWrong, lookOf } from "./mods.js";
import { kept } from "./source.js";

const DRAFT_READ_EVERY = 700;
const FEEDS_READ_EVERY = 2000;
// While a mod shows pages, so that one an agent just saved is there about as soon as it is done.
const PAGES_READ_EVERY = 800;

// The feeds of the mods that are on, read again and again while one of them has any: {folder, feeds, problem}, or
// null before the first read. While Lillignode does not answer it stays as it was; each feed says how old it is.
// What the mods keep comes with it, and is kept with `store`, given beside it.
export function useFeeds(source, wanted, pages) {
  const [got, setGot] = useState(null), changes = useRef(0);
  // One that was asked for before a change was kept may not know of it, so it is left out.
  const read = useCallback(async () => { const n = changes.current, now = await source.feeds(); if (now.feeds && n === changes.current) setGot((was) => kept(was, now)); }, [source]);
  const store = useCallback(async (what) => { changes.current++; const done = await source.mod({ action: "store", ...what }); changes.current++; await read(); return done; }, [source, read]);
  useEffect(() => {
    if (!wanted) return undefined;
    read();
    const timer = setInterval(() => { if (!document.hidden) read(); }, pages ? PAGES_READ_EVERY : FEEDS_READ_EVERY);
    return () => clearInterval(timer);
  }, [read, wanted, pages]);
  return [wanted ? got : null, store];
}

// The mods, read when the page opens, when one is changed, and again and again while a draft is being written.
// A draft that cannot be used as it was just saved is shown as it was before, with what is wrong in `problem`.
export function useMods(source, ready) {
  const [got, setGot] = useState(null), good = useRef(new Map()), told = useRef(new Map());
  const [broken, setBroken] = useState({}); // what a draft's own code ran into, by id: {check, words}
  const read = useCallback(async () => { const now = await source.mods(); setGot((was) => (now.mods || !was || !was.mods ? kept(was, now) : was)); return now; }, [source]);
  useEffect(() => { if (ready) read(); }, [ready, read]);
  const writing = !!(got && got.mods && got.mods.some((m) => m.draft && (m.on || m.waits)));
  useEffect(() => {
    if (!writing) return undefined;
    const timer = setInterval(() => { if (!document.hidden) read(); }, DRAFT_READ_EVERY);
    return () => clearInterval(timer);
  }, [writing, read]);

  const list = useMemo(() => ((got && got.mods) || []).map((m) => {
    const look = lookOf(m.look), wrong = m.problem || look.wrong || layoutWrong(m.layout, m.pane), now = { ...m, tokens: look.values, problem: wrong || null, saved: m.check };
    if (!m.draft || !(m.on || m.waits)) return { ...now, on: m.on && !wrong };
    if (!wrong && m.on) { good.current.set(m.id, now); return now; }
    const was = good.current.get(m.id);
    // What it newly wants is not given until it is allowed; until then it runs as it was.
    return was ? { ...was, settings: m.problem ? was.settings : m.settings, problem: now.problem, saved: m.check, waits: m.waits, new: m.new } : { ...now, on: false };
  }), [got]);

  // Tells whoever writes a draft how its newest save went, in a file beside it. Once for each save and answer.
  const heard = useCallback((id, check, words) => setBroken((was) => ({ ...was, [id]: { check, words } })), []);
  useEffect(() => {
    for (const m of list.filter((d) => d.draft && (d.on || d.waits))) {
      const ran = broken[m.id] && broken[m.id].check === m.saved ? broken[m.id].words : null;
      const words = m.problem || (m.waits ? "It wants something new, and waits for the person to allow it on the page." : m.pane ? ran : "");
      if (words === null || told.current.get(m.id) === m.saved + words) continue;
      told.current.set(m.id, m.saved + words);
      source.mod({ action: "problem", id: m.id, words });
    }
  }, [list, broken, source]);

  const act = useCallback(async (what) => { const answer = await source.mod(what); await read(); return answer; }, [source, read]);
  return useMemo(() => ({ list, broken, box: got && got.box, folder: got && got.folder, windows: !!(got && got.windows), problem: got && got.problem, read, act, heard }), [list, broken, got, read, act, heard]);
}
