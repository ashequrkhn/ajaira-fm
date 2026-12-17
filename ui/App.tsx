import React, { useEffect, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Copy,
  Crosshair,
  Headphones,
  Mic,
  Minus,
  MoreHorizontal,
  Palette,
  Play,
  Plus,
  Search,
  SlidersHorizontal,
  Speaker,
  Square,
  Tag,
  Trash2,
  X,
} from "lucide-react";
import {
  BUFFER_OPTIONS,
  BufferSizeOption,
  ClipMetadata,
  FullStateDto,
  HOTKEY_OPTIONS,
  ImportPreviewDto,
  MeterSnapshot,
  THEME_OPTIONS,
  ThemeOption,
  TelemetryDto,
  WheelHotkeyOption,
  formatDuration,
  themeAccents,
} from "./types";

const EMPTY_METERS: MeterSnapshot = {
  input_db: -100,
  output_total_db: -100,
  output_clips_db: -100,
  output_mic_db: -100,
  monitor_total_db: -100,
  monitor_clips_db: -100,
  monitor_mic_db: -100,
};

function VerticalMeters({
  channels,
}: {
  channels: { label: string; db: number }[];
}) {
  const segments = 20;
  return (
    <div className="vmeters-wrap">
      <div className="vmeter-scale">
        <span className="vmeter-tick" style={{ top: "2%" }}>
          0
        </span>
        <span className="vmeter-tick" style={{ top: "26%" }}>
          -25
        </span>
        <span className="vmeter-tick" style={{ top: "50%" }}>
          -50
        </span>
        <span className="vmeter-tick" style={{ top: "74%" }}>
          -75
        </span>
        <span className="vmeter-tick" style={{ top: "96%" }}>
          -100
        </span>
      </div>
      <div className="vmeter-cols">
        {channels.map((ch) => {
          const val = Math.max(-100, Math.min(0, ch.db));
          const norm = (val + 100) / 100;
          const lit = Math.round(norm * segments);
          const valColor =
            val > -10
              ? "#EF4444"
              : val > -28
              ? "#F59E0B"
              : "var(--text-muted)";
          return (
            <div className="vmeter-col" key={ch.label}>
              <div className="vmeter-bar">
                {Array.from({ length: segments }).map((_, i) => {
                  const frac = (i + 1) / segments;
                  const base =
                    frac > 0.9
                      ? "#EF4444"
                      : frac > 0.72
                      ? "#F59E0B"
                      : "#10B981";
                  return (
                    <div
                      key={i}
                      className="vmeter-seg"
                      style={{
                        background: base,
                        opacity: i < lit ? 1 : 0.14,
                        boxShadow:
                          i < lit && frac > 0.85
                            ? `0 0 6px ${base}`
                            : undefined,
                      }}
                    />
                  );
                })}
              </div>
              <span className="vmeter-name">{ch.label}</span>
              <span className="vmeter-db" style={{ color: valColor }}>
                {Math.round(val)}
              </span>
            </div>
          );
        })}
      </div>
    </div>
  );
}

const SLIDER_TICKS = [
  { pct: 0, label: "0%", cls: "first" },
  { pct: 25, label: "50%", cls: "" },
  { pct: 50, label: "100%", cls: "" },
  { pct: 75, label: "150%", cls: "" },
  { pct: 100, label: "200%", cls: "last" },
];

const SLIDER_SNAP_POINTS = [0, 0.5, 1.0, 1.5, 2.0];
const SLIDER_SNAP_THRESHOLD = 0.04;

function snapVolume(val: number): number {
  for (const pt of SLIDER_SNAP_POINTS) {
    if (Math.abs(val - pt) <= SLIDER_SNAP_THRESHOLD) {
      return pt;
    }
  }
  return val;
}

function VolumeSlider({
  label,
  value,
  onChange,
  onCommit,
}: {
  label: string;
  value: number;
  onChange: (val: number) => void;
  onCommit: () => void;
}) {
  const rowRef = useRef<HTMLDivElement | null>(null);
  const pointerActiveRef = useRef(false);
  const commitTimerRef = useRef<number | null>(null);
  const latestRef = useRef({ value, onChange, onCommit });
  latestRef.current = { value, onChange, onCommit };

  useEffect(() => {
    const el = rowRef.current;
    if (!el) return;
    const handleWheel = (e: WheelEvent) => {
      if (e.deltaY === 0) return;
      e.preventDefault();
      e.stopPropagation();
      const { value: cur, onChange: emitChange, onCommit: emitCommit } = latestRef.current;
      const dir = e.deltaY < 0 ? 1 : -1;
      const step = e.shiftKey ? 0.01 : 0.02;
      const next = Math.max(0, Math.min(2, Math.round((cur + dir * step) * 100) / 100));
      if (next !== cur) {
        emitChange(next);
      }
      if (commitTimerRef.current !== null) {
        window.clearTimeout(commitTimerRef.current);
      }
      commitTimerRef.current = window.setTimeout(() => {
        commitTimerRef.current = null;
        emitCommit();
      }, 250);
    };
    el.addEventListener("wheel", handleWheel, { passive: false });
    return () => {
      el.removeEventListener("wheel", handleWheel);
      if (commitTimerRef.current !== null) {
        window.clearTimeout(commitTimerRef.current);
      }
    };
  }, []);

  const pct = Math.max(0, Math.min(100, (value / 2.0) * 100));
  return (
    <div className="slider-row" ref={rowRef}>
      <div className="slider-label">
        <span>{label}</span>
        <span>{Math.round(value * 100)}%</span>
      </div>
      <div className="slider-track-wrap">
        <div className="slider-rail" />
        <div className="slider-fill-glow" style={{ width: `${pct}%` }} />
        <input
          type="range"
          min={0}
          max={2}
          step={0.01}
          value={value}
          onPointerDown={() => {
            pointerActiveRef.current = true;
          }}
          onChange={(e) => {
            const raw = parseFloat(e.target.value);
            onChange(pointerActiveRef.current ? snapVolume(raw) : raw);
          }}
          onPointerUp={() => {
            pointerActiveRef.current = false;
            onCommit();
          }}
          onPointerCancel={() => {
            pointerActiveRef.current = false;
          }}
          onKeyUp={onCommit}
        />
      </div>
      <div className="slider-ticks">
        {SLIDER_TICKS.map((t) => (
          <div
            key={t.label}
            className={`slider-tick ${t.cls}`}
            style={{ left: `${t.pct}%` }}
          >
            <span className="slider-tick-mark" />
            <span>{t.label}</span>
          </div>
        ))}
      </div>
    </div>
  );
}

export default function App() {
  const [state, setState] = useState<FullStateDto | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [meters, setMeters] = useState<MeterSnapshot>(EMPTY_METERS);
  const [activeMap, setActiveMap] = useState<
    Record<string, { elapsed: number; total: number }>
  >({});

  const [searchQuery, setSearchQuery] = useState("");
  const [searchOpen, setSearchOpen] = useState(false);
  const [selectedCat, setSelectedCat] = useState<string | null>(null);
  const [catMenuOpen, setCatMenuOpen] = useState(false);
  const [catFilterText, setCatFilterText] = useState("");
  const [showIo, setShowIo] = useState(true);
  const [ioWidth, setIoWidth] = useState(350);
  const [resizingIo, setResizingIo] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [draggingFile, setDraggingFile] = useState(false);
  const [isMaximized, setIsMaximized] = useState(false);

  // Inspect Modal
  const [inspectClip, setInspectClip] = useState<{
    id: string;
    name: string;
    color_index: number;
    tags: string[];
    newTag: string;
    relative_path: string;
    error?: string;
  } | null>(null);

  // Import & Trim Modal
  const [importModal, setImportModal] = useState<{
    preview: ImportPreviewDto;
    name: string;
    color_index: number;
    tags: string[];
    newTag: string;
    startSecs: number;
    endSecs: number;
    replacingClipId: string | null;
    draggingHandle: "start" | "end" | null;
    error?: string;
  } | null>(null);

  const searchRef = useRef<HTMLDivElement>(null);
  const catRef = useRef<HTMLDivElement>(null);
  const waveTrimRef = useRef<HTMLDivElement>(null);
  const prevThemeRef = useRef<ThemeOption | null>(null);
  const themeTimerRef = useRef<number | null>(null);

  const applyTheme = (
    nextTheme: ThemeOption,
    animate: boolean,
    syncStateUpdate?: () => void
  ) => {
    const prev = prevThemeRef.current;
    prevThemeRef.current = nextTheme;
    const commitDom = () => {
      if (syncStateUpdate) {
        flushSync(syncStateUpdate);
      }
      document.documentElement.setAttribute("data-theme", nextTheme);
    };

    if (animate && prev && prev !== nextTheme) {
      const doc = document as Document & {
        startViewTransition?: (cb: () => void) => { finished: Promise<void> };
      };
      if (typeof doc.startViewTransition === "function") {
        doc.startViewTransition(commitDom);
        return;
      }
      document.documentElement.classList.add("theme-transitioning");
      if (themeTimerRef.current !== null) {
        window.clearTimeout(themeTimerRef.current);
      }
      themeTimerRef.current = window.setTimeout(() => {
        document.documentElement.classList.remove("theme-transitioning");
        themeTimerRef.current = null;
      }, 420);
    }
    commitDom();
  };

  useEffect(() => {
    invoke<FullStateDto>("get_state")
      .then((dto) => {
        setState(dto);
        applyTheme(dto.io.theme, false);
        if (dto.audio_error || dto.hotkey_error) {
          setStatusMsg(dto.audio_error || dto.hotkey_error);
        }
      })
      .catch((err) => {
        setLoadError(String(err));
      });

    const unlistenState = listen<FullStateDto>("state-updated", (e) => {
      applyTheme(e.payload.io.theme, true, () => setState(e.payload));
      setStatusMsg(e.payload.audio_error || e.payload.hotkey_error || null);
    });

    const appWin = getCurrentWindow();
    appWin.isMaximized().then(setIsMaximized).catch(() => {});
    const unlistenResize = appWin.onResized(() => {
      appWin.isMaximized().then(setIsMaximized).catch(() => {});
    });

    let unlistenDrop: Promise<() => void> | null = null;
    try {
      unlistenDrop = getCurrentWebview().onDragDropEvent((event) => {
        if (event.payload.type === "over") {
          setDraggingFile(true);
        } else if (event.payload.type === "leave") {
          setDraggingFile(false);
        } else if (event.payload.type === "drop") {
          setDraggingFile(false);
          const path = event.payload.paths?.[0];
          if (path) {
            openImportFromPath(path, null);
          }
        }
      });
    } catch (e) {
      console.warn("DragDrop listener unavailable:", e);
    }

    const timer = setInterval(() => {
      invoke<TelemetryDto>("get_telemetry")
        .then((t) => {
          setMeters(t.meters);
          const next: Record<string, { elapsed: number; total: number }> = {};
          for (const a of t.active) {
            next[a.id] = { elapsed: a.elapsed_secs, total: a.total_secs };
          }
          setActiveMap(next);
        })
        .catch(() => {});
    }, 33);

    return () => {
      unlistenState.then((fn) => fn()).catch(() => {});
      unlistenResize.then((fn) => fn()).catch(() => {});
      unlistenDrop?.then((fn) => fn()).catch(() => {});
      clearInterval(timer);
    };
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (searchOpen) setSearchOpen(false);
        else if (catMenuOpen) setCatMenuOpen(false);
        else if (importModal) {
          invoke("discard_import", { importId: importModal.preview.import_id });
          setImportModal(null);
        } else if (inspectClip) {
          setInspectClip(null);
        } else {
          invoke("stop_all");
        }
      }
    };
    const onClickOutside = (e: MouseEvent) => {
      if (searchRef.current && !searchRef.current.contains(e.target as Node)) {
        setSearchOpen(false);
      }
      if (catRef.current && !catRef.current.contains(e.target as Node)) {
        setCatMenuOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("mousedown", onClickOutside);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("mousedown", onClickOutside);
    };
  }, [searchOpen, catMenuOpen, importModal, inspectClip]);

  useEffect(() => {
    if (!resizingIo) return;
    const onMove = (e: MouseEvent) => {
      const next = Math.max(260, Math.min(620, window.innerWidth - e.clientX));
      setIoWidth(next);
    };
    const onUp = () => setResizingIo(false);
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, [resizingIo]);

  async function openImportFromPath(
    path: string,
    replacingClipId: string | null
  ) {
    try {
      const preview = await invoke<ImportPreviewDto>("prepare_import_audio", {
        path,
        replacingClipId,
      });
      setImportModal({
        preview,
        name: preview.default_name,
        color_index: preview.color_index,
        tags: preview.tags,
        newTag: "",
        startSecs: 0,
        endSecs: preview.duration_secs,
        replacingClipId,
        draggingHandle: null,
      });
      setStatusMsg(null);
    } catch (err) {
      setStatusMsg(String(err));
    }
  }

  async function pickAudioFile(replacingClipId: string | null) {
    const selected = await open({
      multiple: false,
      filters: [
        {
          name: "Audio Files",
          extensions: ["mp3", "wav", "ogg", "flac", "m4a", "aac"],
        },
      ],
    });
    if (typeof selected === "string") {
      await openImportFromPath(selected, replacingClipId);
    }
  }

  const theme: ThemeOption = state?.io.theme ?? "BroadcastMidnight";
  const accents = themeAccents(theme);

  const catCounts = useMemo(() => {
    const map: Record<string, number> = {};
    if (!state) return map;
    for (const c of state.clips) {
      const nonEmpty = c.tags.filter((t) => t.trim().length > 0);
      if (nonEmpty.length === 0) {
        map["uncategorized"] = (map["uncategorized"] ?? 0) + 1;
      } else {
        for (const t of nonEmpty) {
          const k = t.trim().toLowerCase();
          map[k] = (map[k] ?? 0) + 1;
        }
      }
    }
    return map;
  }, [state]);

  const filteredClips = useMemo(() => {
    if (!state) return [];
    const q = searchQuery.trim().toLowerCase();
    const sel = selectedCat?.toLowerCase() ?? null;
    return state.clips.filter((c) => {
      const nonEmpty = c.tags.filter((t) => t.trim().length > 0);
      const matchCat =
        !sel ||
        (sel === "uncategorized"
          ? nonEmpty.length === 0
          : nonEmpty.some((t) => t.trim().toLowerCase() === sel));
      const matchQ =
        !q ||
        c.name.toLowerCase().includes(q) ||
        c.tags.some((t) => t.toLowerCase().includes(q));
      return matchCat && matchQ;
    });
  }, [state, searchQuery, selectedCat]);

  const bigSearch = useMemo(() => {
    if (!state) return { clips: [], tagged: [], cats: [] };
    const q = searchQuery.trim().toLowerCase();
    if (!q) return { clips: [], tagged: [], cats: [] };
    const clips = state.clips
      .filter((c) => c.name.toLowerCase().includes(q))
      .slice(0, 6);
    const tagged = state.clips
      .map((c) => ({
        clip: c,
        tag: c.tags.find((t) => t.toLowerCase().includes(q)),
      }))
      .filter((x): x is { clip: ClipMetadata; tag: string } => Boolean(x.tag))
      .slice(0, 6);
    const cats = state.categories
      .filter((cat) => cat.toLowerCase().includes(q))
      .slice(0, 6);
    return { clips, tagged, cats };
  }, [state, searchQuery]);

  if (!state) {
    return (
      <div
        className="app-shell"
        style={{
          alignItems: "center",
          justifyContent: "center",
          gap: "10px",
          padding: "24px",
        }}
      >
        <div>{loadError ? "Failed to initialize Ajaira FM:" : "Loading Ajaira FM..."}</div>
        {loadError && (
          <div style={{ color: "var(--danger)", fontSize: "13px" }}>{loadError}</div>
        )}
      </div>
    );
  }

  const badgeInfo =
    theme === "BroadcastMidnight"
      ? { text: "ON AIR", color: "#EF4444" }
      : theme === "TactileSynth"
      ? { text: "OP-1", color: "#14B8A6" }
      : theme === "NeonCyber"
      ? { text: "CYBER FM", color: "#EC4899" }
      : null;

  const activeCount = Object.keys(activeMap).filter(
    (k) => k !== "__preview__"
  ).length;

  return (
    <div className="app-shell">
      {/* Custom Themed Title Bar */}
      <div className="titlebar" data-tauri-drag-region>
        <div className="titlebar-left">
          <span className="titlebar-dot" />
          <span className="titlebar-title">Ajaira FM</span>
        </div>
        <div className="titlebar-controls">
          <button
            className="titlebar-btn"
            title="Minimize"
            onClick={() => getCurrentWindow().minimize()}
          >
            <Minus size={14} />
          </button>
          <button
            className="titlebar-btn"
            title={isMaximized ? "Restore" : "Maximize"}
            onClick={() => getCurrentWindow().toggleMaximize()}
          >
            {isMaximized ? (
              <Copy size={11} style={{ transform: "scaleX(-1)" }} />
            ) : (
              <Square size={11} />
            )}
          </button>
          <button
            className="titlebar-btn close"
            title="Close"
            onClick={() => getCurrentWindow().close()}
          >
            <X size={14} />
          </button>
        </div>
      </div>

      {/* Top Control Bar */}
      <header className="topbar">
        <div className="topbar-left">
          <div className="brand">
            <span>AJAIRA FM</span>
            {badgeInfo && (
              <span className="badge" style={{ color: badgeInfo.color }}>
                {badgeInfo.text}
              </span>
            )}
          </div>

          <div className="search-wrap" ref={searchRef}>
            <Search size={14} className="search-icon" />
            <input
              className="search-input"
              placeholder="Search clips, tags..."
              value={searchQuery}
              onFocus={() => {
                if (searchQuery.trim()) setSearchOpen(true);
              }}
              onChange={(e) => {
                setSearchQuery(e.target.value);
                setSearchOpen(e.target.value.trim().length > 0);
              }}
            />
            {searchQuery && (
              <button
                className="search-clear"
                onClick={() => {
                  setSearchQuery("");
                  setSearchOpen(false);
                }}
              >
                <X size={13} />
              </button>
            )}

            {searchOpen && searchQuery.trim() && (
              <div
                className="dropdown-panel"
                style={{ top: "38px", left: 0, width: "360px" }}
              >
                {bigSearch.clips.length === 0 &&
                bigSearch.tagged.length === 0 &&
                bigSearch.cats.length === 0 ? (
                  <div
                    style={{
                      fontSize: "12px",
                      color: "var(--text-muted)",
                      padding: "4px",
                    }}
                  >
                    No matching clips, tags, or categories
                  </div>
                ) : (
                  <>
                    {bigSearch.clips.length > 0 && (
                      <div className="search-section clips">
                        <div
                          style={{
                            fontSize: "11px",
                            fontWeight: 700,
                            color: "#10B981",
                            marginBottom: "4px",
                          }}
                        >
                          Clips
                        </div>
                        {bigSearch.clips.map((c) => (
                          <button
                            key={c.id}
                            className="search-item"
                            onClick={() => {
                              invoke("play_clip", { id: c.id });
                              setSearchOpen(false);
                            }}
                          >
                            <span>{c.name}</span>
                          </button>
                        ))}
                      </div>
                    )}
                    {bigSearch.tagged.length > 0 && (
                      <div className="search-section tags">
                        <div
                          style={{
                            fontSize: "11px",
                            fontWeight: 700,
                            color: "#38BDF8",
                            marginBottom: "4px",
                          }}
                        >
                          Tags
                        </div>
                        {bigSearch.tagged.map(({ clip, tag }) => (
                          <button
                            key={clip.id}
                            className="search-item"
                            onClick={() => {
                              invoke("play_clip", { id: clip.id });
                              setSearchOpen(false);
                            }}
                          >
                            <span>{clip.name}</span>
                            <span
                              style={{
                                fontSize: "11px",
                                color: "var(--text-muted)",
                              }}
                            >
                              tag {tag}
                            </span>
                          </button>
                        ))}
                      </div>
                    )}
                    {bigSearch.cats.length > 0 && (
                      <div className="search-section cats" style={{ marginBottom: 0 }}>
                        <div
                          style={{
                            fontSize: "11px",
                            fontWeight: 700,
                            color: "#F59E0B",
                            marginBottom: "4px",
                          }}
                        >
                          Categories
                        </div>
                        {bigSearch.cats.map((cat) => (
                          <button
                            key={cat}
                            className="search-item"
                            onClick={() => {
                              setSelectedCat(cat);
                              setSearchQuery("");
                              setSearchOpen(false);
                            }}
                          >
                            <span>{cat}</span>
                          </button>
                        ))}
                      </div>
                    )}
                  </>
                )}
              </div>
            )}
          </div>

          {/* Searchable Category / Tags Dropdown */}
          <div style={{ position: "relative" }} ref={catRef}>
            <button
              className="btn"
              onClick={() => setCatMenuOpen((v) => !v)}
              style={{ maxWidth: "150px" }}
            >
              <Tag size={13} />
              <span
                style={{
                  overflow: "hidden",
                  textOverflow: "ellipsis",
                  whiteSpace: "nowrap",
                }}
              >
                {selectedCat ?? "All Clips"}
              </span>
            </button>
            {catMenuOpen && (
              <div
                className="dropdown-panel"
                style={{ top: "38px", left: 0, width: "220px" }}
              >
                <button
                  className="search-item"
                  style={{
                    fontWeight: selectedCat === null ? 700 : 400,
                    color:
                      selectedCat === null
                        ? "var(--primary)"
                        : "var(--text-primary)",
                  }}
                  onClick={() => {
                    setSelectedCat(null);
                    setCatMenuOpen(false);
                  }}
                >
                  <span>All Clips</span>
                  <span>{state.clips.length}</span>
                </button>
                <div
                  style={{
                    height: "1px",
                    background: "var(--border-idle)",
                    margin: "6px 0",
                  }}
                />
                <input
                  className="text-input"
                  style={{ height: "28px", fontSize: "12px", marginBottom: "6px" }}
                  placeholder="Filter tags..."
                  value={catFilterText}
                  onChange={(e) => setCatFilterText(e.target.value)}
                />
                <div style={{ maxHeight: "220px", overflowY: "auto" }}>
                  {state.categories
                    .filter((cat) =>
                      cat.toLowerCase().includes(catFilterText.trim().toLowerCase())
                    )
                    .map((cat) => (
                      <button
                        key={cat}
                        className="search-item"
                        style={{
                          fontWeight:
                            selectedCat?.toLowerCase() === cat.toLowerCase()
                              ? 700
                              : 400,
                          color:
                            selectedCat?.toLowerCase() === cat.toLowerCase()
                              ? "var(--primary)"
                              : "var(--text-primary)",
                        }}
                        onClick={() => {
                          setSelectedCat(cat);
                          setCatMenuOpen(false);
                        }}
                      >
                        <span>{cat}</span>
                        <span style={{ color: "var(--text-muted)" }}>
                          {catCounts[cat.toLowerCase()] ?? 0}
                        </span>
                      </button>
                    ))}
                </div>
              </div>
            )}
          </div>

          <button
            className={`btn ${state.io.overlap_mode ? "active" : ""}`}
            onClick={() =>
              invoke("set_overlap", { overlap: !state.io.overlap_mode })
            }
          >
            Overlap
          </button>

          <button
            className={`btn ${showIo ? "active" : ""}`}
            onClick={() => setShowIo((v) => !v)}
          >
            <SlidersHorizontal size={13} />
            I/O
          </button>
        </div>

        <div className="topbar-right">
          <div style={{ display: "flex", alignItems: "center", gap: "4px" }}>
            <Crosshair size={13} color="var(--text-muted)" />
            <select
              className="select-btn"
              value={state.io.wheel_hotkey}
              onChange={(e) =>
                invoke("set_wheel_hotkey", {
                  hotkey: e.target.value as WheelHotkeyOption,
                })
              }
            >
              {HOTKEY_OPTIONS.map((o) => (
                <option key={o.value} value={o.value}>
                  {o.label}
                </option>
              ))}
            </select>
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: "4px" }}>
            <Palette size={13} color="var(--text-muted)" />
            <select
              className="select-btn"
              value={state.io.theme}
              onChange={(e) => {
                const nextTheme = e.target.value as ThemeOption;
                applyTheme(nextTheme, true, () =>
                  setState((prev) =>
                    prev ? { ...prev, io: { ...prev.io, theme: nextTheme } } : prev
                  )
                );
                invoke("set_theme", { theme: nextTheme });
              }}
            >
              {THEME_OPTIONS.map((o) => (
                <option key={o.value} value={o.value}>
                  {o.label}
                </option>
              ))}
            </select>
          </div>

          <button className="btn btn-danger" onClick={() => invoke("stop_all")}>
            <Square size={12} fill="currentColor" />
            Stop All
          </button>

          <button
            className="btn btn-primary"
            onClick={() => pickAudioFile(null)}
          >
            <Plus size={14} />
            Add Clip
          </button>
        </div>
      </header>

      {/* Main Content */}
      <div className="workspace">
        <main className="pad-area">
          {filteredClips.length === 0 ? (
            <div
              style={{
                height: "100%",
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                color: "var(--text-muted)",
                fontSize: "15px",
              }}
            >
              {state.clips.length === 0
                ? "No clips yet — click '+ Add Clip' or drag & drop audio files anywhere"
                : "No clips match the current filter"}
            </div>
          ) : (
            <div className="pad-grid">
              {filteredClips.map((clip) => {
                const playback = activeMap[clip.id];
                const isPlaying = Boolean(playback);
                const progress = playback
                  ? Math.min(1, playback.elapsed / Math.max(0.01, playback.total))
                  : 0;
                const accent = accents[clip.color_index % accents.length];

                return (
                  <div
                    key={clip.id}
                    className={`pad-card ${isPlaying ? "playing" : ""}`}
                    style={{ "--pad-accent": accent } as React.CSSProperties}
                    onClick={() => {
                      if (isPlaying) {
                        invoke("stop_clip", { id: clip.id });
                      } else {
                        invoke("play_clip", { id: clip.id });
                      }
                    }}
                    onContextMenu={(e) => {
                      e.preventDefault();
                      setInspectClip({
                        id: clip.id,
                        name: clip.name,
                        color_index: clip.color_index,
                        tags: [...clip.tags],
                        newTag: "",
                        relative_path: clip.relative_path,
                      });
                    }}
                  >
                    <div className="pad-accent-bar" />
                    <div className="pad-header">
                      <div style={{ minWidth: 0 }}>
                        <div className="pad-title">{clip.name}</div>
                        <div className="pad-duration">
                          {formatDuration(clip.duration_secs)}
                        </div>
                      </div>
                      <div
                        className="pad-actions"
                        onClick={(e) => e.stopPropagation()}
                      >
                        <button
                          className="icon-btn"
                          title="Inspect clip"
                          onClick={() =>
                            setInspectClip({
                              id: clip.id,
                              name: clip.name,
                              color_index: clip.color_index,
                              tags: [...clip.tags],
                              newTag: "",
                              relative_path: clip.relative_path,
                            })
                          }
                        >
                          <MoreHorizontal size={14} />
                        </button>
                        <button
                          className="icon-btn danger"
                          title="Delete clip"
                          onClick={() => invoke("delete_clip", { id: clip.id })}
                        >
                          <Trash2 size={13} />
                        </button>
                      </div>
                    </div>

                    <div className="pad-middle">
                      <div className="play-btn">
                        {isPlaying ? (
                          <Square size={12} fill="currentColor" />
                        ) : (
                          <Play size={13} fill="currentColor" />
                        )}
                      </div>
                      <div className="waveform">
                        {clip.waveform_peaks.slice(0, 32).map((pk, idx) => {
                          const frac = idx / 32;
                          const cls = isPlaying
                            ? frac <= progress
                              ? "wave-bar active"
                              : "wave-bar dim"
                            : "wave-bar";
                          return (
                            <div
                              key={idx}
                              className={cls}
                              style={{ height: `${Math.max(12, pk * 100)}%` }}
                            />
                          );
                        })}
                      </div>
                    </div>

                    <div className="pad-footer">
                      {playback ? (
                        <div className="progress-row">
                          <div className="progress-track">
                            <div
                              className="progress-fill"
                              style={{ width: `${progress * 100}%` }}
                            />
                          </div>
                          <span className="progress-time">
                            {formatDuration(playback.elapsed)} /{" "}
                            {formatDuration(playback.total)}
                          </span>
                        </div>
                      ) : (
                        clip.tags.slice(0, 3).map((t) => (
                          <span className="tag-pill" key={t}>
                            {t}
                          </span>
                        ))
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </main>

        {/* Right I/O Mixer Panel (Resizable) */}
        {showIo && (
          <>
            <div
              className={`io-resizer ${resizingIo ? "resizing" : ""}`}
              onMouseDown={() => setResizingIo(true)}
              title="Drag to resize I/O Mixer"
            />
            <aside className="io-panel" style={{ width: `${ioWidth}px` }}>
            <div
              style={{
                display: "flex",
                justifyContent: "space-between",
                alignItems: "center",
              }}
            >
              <span
                style={{
                  fontSize: "12px",
                  fontWeight: 700,
                  letterSpacing: "0.06em",
                }}
              >
                I/O MIXER
              </span>
              <select
                className="select-btn"
                style={{ height: "26px", fontSize: "11.5px" }}
                value={state.io.buffer_size}
                onChange={(e) =>
                  invoke("set_io_devices", {
                    inputDevice: state.io.input_device,
                    outputDevice: state.io.output_device,
                    monitorDevice: state.io.monitor_device,
                    bufferSize: e.target.value as BufferSizeOption,
                  })
                }
              >
                {BUFFER_OPTIONS.map((b) => (
                  <option key={b.value} value={b.value}>
                    Buffer: {b.label}
                  </option>
                ))}
              </select>
            </div>

            {/* INPUT */}
            <div className="io-card">
              <div className="io-card-title" style={{ color: "#10B981" }}>
                <Mic size={13} />
                Input (Microphone)
              </div>
              <select
                className="device-select"
                value={state.io.input_device ?? ""}
                onChange={(e) =>
                  invoke("set_io_devices", {
                    inputDevice: e.target.value || null,
                    outputDevice: state.io.output_device,
                    monitorDevice: state.io.monitor_device,
                    bufferSize: state.io.buffer_size,
                  })
                }
              >
                {state.input_devices.map((d) => (
                  <option key={d} value={d}>
                    {d}
                  </option>
                ))}
              </select>
              <VolumeSlider
                label="Input Level"
                value={state.io.input_level}
                onChange={(val) => {
                  setState((prev) =>
                    prev ? { ...prev, io: { ...prev.io, input_level: val } } : prev
                  );
                  invoke("set_live_gains", {
                    inputLevel: val,
                    outputMicLevel: state.io.output_mic_level,
                    outputClipsLevel: state.io.output_clips_level,
                    monitorMicLevel: state.io.monitor_mic_level,
                    monitorClipsLevel: state.io.monitor_clips_level,
                  });
                }}
                onCommit={() => invoke("save_io_gains")}
              />
              <VerticalMeters
                channels={[{ label: "Mic In", db: meters.input_db }]}
              />
            </div>

            {/* OUTPUT */}
            <div className="io-card">
              <div className="io-card-title" style={{ color: "#38BDF8" }}>
                <Speaker size={13} />
                Output (Destination)
              </div>
              <select
                className="device-select"
                value={state.io.output_device ?? ""}
                onChange={(e) =>
                  invoke("set_io_devices", {
                    inputDevice: state.io.input_device,
                    outputDevice: e.target.value || null,
                    monitorDevice: state.io.monitor_device,
                    bufferSize: state.io.buffer_size,
                  })
                }
              >
                {state.output_devices.map((d) => (
                  <option key={d} value={d}>
                    {d}
                  </option>
                ))}
              </select>
              <VolumeSlider
                label="Output Mic"
                value={state.io.output_mic_level}
                onChange={(val) => {
                  setState((prev) =>
                    prev
                      ? { ...prev, io: { ...prev.io, output_mic_level: val } }
                      : prev
                  );
                  invoke("set_live_gains", {
                    inputLevel: state.io.input_level,
                    outputMicLevel: val,
                    outputClipsLevel: state.io.output_clips_level,
                    monitorMicLevel: state.io.monitor_mic_level,
                    monitorClipsLevel: state.io.monitor_clips_level,
                  });
                }}
                onCommit={() => invoke("save_io_gains")}
              />
              <VolumeSlider
                label="Output Soundboard"
                value={state.io.output_clips_level}
                onChange={(val) => {
                  setState((prev) =>
                    prev
                      ? {
                          ...prev,
                          io: { ...prev.io, output_clips_level: val },
                        }
                      : prev
                  );
                  invoke("set_live_gains", {
                    inputLevel: state.io.input_level,
                    outputMicLevel: state.io.output_mic_level,
                    outputClipsLevel: val,
                    monitorMicLevel: state.io.monitor_mic_level,
                    monitorClipsLevel: state.io.monitor_clips_level,
                  });
                }}
                onCommit={() => invoke("save_io_gains")}
              />
              <VerticalMeters
                channels={[
                  { label: "Total", db: meters.output_total_db },
                  { label: "Clips", db: meters.output_clips_db },
                  { label: "Mic", db: meters.output_mic_db },
                ]}
              />
            </div>

            {/* MONITOR */}
            <div className="io-card">
              <div className="io-card-title" style={{ color: "#A855F7" }}>
                <Headphones size={13} />
                Monitor (Local Mix)
              </div>
              <select
                className="device-select"
                value={state.io.monitor_device ?? ""}
                onChange={(e) =>
                  invoke("set_io_devices", {
                    inputDevice: state.io.input_device,
                    outputDevice: state.io.output_device,
                    monitorDevice: e.target.value || null,
                    bufferSize: state.io.buffer_size,
                  })
                }
              >
                {state.output_devices.map((d) => (
                  <option key={d} value={d}>
                    {d}
                  </option>
                ))}
              </select>
              <VolumeSlider
                label="Monitor Mic"
                value={state.io.monitor_mic_level}
                onChange={(val) => {
                  setState((prev) =>
                    prev
                      ? { ...prev, io: { ...prev.io, monitor_mic_level: val } }
                      : prev
                  );
                  invoke("set_live_gains", {
                    inputLevel: state.io.input_level,
                    outputMicLevel: state.io.output_mic_level,
                    outputClipsLevel: state.io.output_clips_level,
                    monitorMicLevel: val,
                    monitorClipsLevel: state.io.monitor_clips_level,
                  });
                }}
                onCommit={() => invoke("save_io_gains")}
              />
              <VolumeSlider
                label="Monitor Soundboard"
                value={state.io.monitor_clips_level}
                onChange={(val) => {
                  setState((prev) =>
                    prev
                      ? { ...prev, io: { ...prev.io, monitor_clips_level: val } }
                      : prev
                  );
                  invoke("set_live_gains", {
                    inputLevel: state.io.input_level,
                    outputMicLevel: state.io.output_mic_level,
                    outputClipsLevel: state.io.output_clips_level,
                    monitorMicLevel: state.io.monitor_mic_level,
                    monitorClipsLevel: val,
                  });
                }}
                onCommit={() => invoke("save_io_gains")}
              />
              <VerticalMeters
                channels={[
                  { label: "Total", db: meters.monitor_total_db },
                  { label: "Clips", db: meters.monitor_clips_db },
                  { label: "Mic", db: meters.monitor_mic_db },
                ]}
              />
            </div>

            {/* APP & TRAY */}
            <div className="io-card">
              <div className="io-card-title" style={{ color: "var(--primary)" }}>
                App &amp; Tray
              </div>
              <label
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  fontSize: "12.5px",
                  cursor: "pointer",
                  padding: "2px 0",
                }}
              >
                <span>Start with Windows</span>
                <input
                  type="checkbox"
                  checked={state.io.start_with_windows}
                  onChange={(e) =>
                    invoke("set_app_behavior", {
                      startWithWindows: e.target.checked,
                      closeToTray: state.io.close_to_tray,
                    })
                  }
                />
              </label>
              <label
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  fontSize: "12.5px",
                  cursor: "pointer",
                  padding: "2px 0",
                }}
              >
                <span>Close minimizes to tray</span>
                <input
                  type="checkbox"
                  checked={state.io.close_to_tray}
                  onChange={(e) =>
                    invoke("set_app_behavior", {
                      startWithWindows: state.io.start_with_windows,
                      closeToTray: e.target.checked,
                    })
                  }
                />
              </label>
            </div>
          </aside>
          </>
        )}
      </div>

      {/* Status Bar */}
      <footer className="status-bar">
        <span>
          {state.clips.length} clips • {state.categories.length} categories •{" "}
          {activeCount} playing • Right-click or '...' to inspect
        </span>
        {statusMsg && (
          <span style={{ color: "var(--text-primary)" }}>{statusMsg}</span>
        )}
      </footer>

      {/* Inspect Clip Modal */}
      {inspectClip && (
        <div
          className="modal-backdrop"
          onClick={() => setInspectClip(null)}
        >
          <div className="modal-card" onClick={(e) => e.stopPropagation()}>
            <div style={{ fontWeight: 700, fontSize: "16px" }}>
              Inspect Clip
            </div>
            <div>
              <div
                style={{
                  fontSize: "12px",
                  color: "var(--text-muted)",
                  marginBottom: "4px",
                }}
              >
                Clip Name
              </div>
              <input
                className="text-input"
                value={inspectClip.name}
                onChange={(e) =>
                  setInspectClip({ ...inspectClip, name: e.target.value })
                }
              />
            </div>

            <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
              <span style={{ fontSize: "12px", color: "var(--text-muted)" }}>
                Accent:
              </span>
              {accents.map((col, idx) => (
                <button
                  key={idx}
                  style={{
                    width: "22px",
                    height: "22px",
                    borderRadius: "6px",
                    background: col,
                    border:
                      inspectClip.color_index % accents.length === idx
                        ? "2px solid #fff"
                        : "1px solid transparent",
                    cursor: "pointer",
                  }}
                  onClick={() =>
                    setInspectClip({ ...inspectClip, color_index: idx })
                  }
                />
              ))}
              <button
                className="btn"
                style={{ marginLeft: "auto" }}
                onClick={() => {
                  const id = inspectClip.id;
                  setInspectClip(null);
                  pickAudioFile(id);
                }}
              >
                Change Audio...
              </button>
            </div>

            <div
              style={{
                borderTop: "1px solid var(--border-idle)",
                paddingTop: "10px",
              }}
            >
              <div
                style={{
                  fontSize: "12px",
                  fontWeight: 600,
                  marginBottom: "6px",
                }}
              >
                Tags (Categories update automatically)
              </div>
              <div
                style={{
                  display: "flex",
                  flexDirection: "column",
                  gap: "6px",
                  maxHeight: "120px",
                  overflowY: "auto",
                  marginBottom: "8px",
                }}
              >
                {inspectClip.tags.map((t, idx) => (
                  <div
                    key={idx}
                    style={{ display: "flex", gap: "6px", alignItems: "center" }}
                  >
                    <input
                      className="text-input"
                      style={{ height: "28px" }}
                      value={t}
                      onChange={(e) => {
                        const copy = [...inspectClip.tags];
                        copy[idx] = e.target.value;
                        setInspectClip({ ...inspectClip, tags: copy });
                      }}
                    />
                    <button
                      className="btn"
                      style={{ height: "28px" }}
                      onClick={() => {
                        const copy = inspectClip.tags.filter(
                          (_, i) => i !== idx
                        );
                        setInspectClip({ ...inspectClip, tags: copy });
                      }}
                    >
                      <X size={13} />
                    </button>
                  </div>
                ))}
              </div>
              <div style={{ display: "flex", gap: "6px" }}>
                <input
                  className="text-input"
                  style={{ height: "30px" }}
                  placeholder="Add tag (e.g. bangla, meme)..."
                  value={inspectClip.newTag}
                  onChange={(e) =>
                    setInspectClip({ ...inspectClip, newTag: e.target.value })
                  }
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && inspectClip.newTag.trim()) {
                      const cand = inspectClip.newTag.trim();
                      if (
                        !inspectClip.tags.some(
                          (x) => x.toLowerCase() === cand.toLowerCase()
                        )
                      ) {
                        setInspectClip({
                          ...inspectClip,
                          tags: [...inspectClip.tags, cand],
                          newTag: "",
                        });
                      } else {
                        setInspectClip({ ...inspectClip, newTag: "" });
                      }
                    }
                  }}
                />
                <button
                  className="btn"
                  style={{ height: "30px" }}
                  onClick={() => {
                    const cand = inspectClip.newTag.trim();
                    if (
                      cand &&
                      !inspectClip.tags.some(
                        (x) => x.toLowerCase() === cand.toLowerCase()
                      )
                    ) {
                      setInspectClip({
                        ...inspectClip,
                        tags: [...inspectClip.tags, cand],
                        newTag: "",
                      });
                    }
                  }}
                >
                  + Add
                </button>
              </div>
            </div>

            {inspectClip.error && (
              <div style={{ color: "var(--danger)", fontSize: "12px" }}>
                {inspectClip.error}
              </div>
            )}

            <div
              style={{
                display: "flex",
                justifyContent: "space-between",
                marginTop: "6px",
              }}
            >
              <button
                className="btn btn-danger"
                onClick={async () => {
                  await invoke("delete_clip", { id: inspectClip.id });
                  setInspectClip(null);
                }}
              >
                Delete Clip
              </button>
              <div style={{ display: "flex", gap: "8px" }}>
                <button
                  className="btn"
                  onClick={() => setInspectClip(null)}
                >
                  Cancel
                </button>
                <button
                  className="btn btn-primary"
                  onClick={async () => {
                    try {
                      await invoke("update_clip_inspect", {
                        id: inspectClip.id,
                        name: inspectClip.name,
                        colorIndex: inspectClip.color_index,
                        tags: inspectClip.tags,
                      });
                      setInspectClip(null);
                    } catch (err) {
                      setInspectClip({ ...inspectClip, error: String(err) });
                    }
                  }}
                >
                  Save Changes
                </button>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* Add & Trim Clip Modal */}
      {importModal && (
        <div className="modal-backdrop">
          <div className="modal-card" onClick={(e) => e.stopPropagation()}>
            <div style={{ fontWeight: 700, fontSize: "16px" }}>
              {importModal.replacingClipId
                ? "Replace & Trim Audio Clip"
                : "Add & Trim Audio Clip"}
            </div>
            <div>
              <div
                style={{
                  fontSize: "12px",
                  color: "var(--text-muted)",
                  marginBottom: "4px",
                }}
              >
                Clip Name (saved to clips/&lt;name&gt;.wav)
              </div>
              <input
                className="text-input"
                value={importModal.name}
                onChange={(e) =>
                  setImportModal({ ...importModal, name: e.target.value })
                }
              />
            </div>

            <div
              ref={waveTrimRef}
              style={{
                position: "relative",
                height: "96px",
                background: "var(--bg-panel)",
                border: "1px solid var(--border-idle)",
                borderRadius: "8px",
                display: "flex",
                alignItems: "center",
                gap: "2px",
                padding: "0 6px",
                overflow: "hidden",
                cursor: "ew-resize",
              }}
              onMouseDown={(e) => {
                const rect = e.currentTarget.getBoundingClientRect();
                const frac = Math.max(
                  0,
                  Math.min(1, (e.clientX - rect.left) / rect.width)
                );
                const t = frac * importModal.preview.duration_secs;
                const dStart = Math.abs(t - importModal.startSecs);
                const dEnd = Math.abs(t - importModal.endSecs);
                setImportModal({
                  ...importModal,
                  draggingHandle: dStart <= dEnd ? "start" : "end",
                });
              }}
              onMouseMove={(e) => {
                if (!importModal.draggingHandle) return;
                const rect = e.currentTarget.getBoundingClientRect();
                const frac = Math.max(
                  0,
                  Math.min(1, (e.clientX - rect.left) / rect.width)
                );
                const t = frac * importModal.preview.duration_secs;
                if (importModal.draggingHandle === "start") {
                  setImportModal({
                    ...importModal,
                    startSecs: Math.max(
                      0,
                      Math.min(importModal.endSecs - 0.05, t)
                    ),
                  });
                } else {
                  setImportModal({
                    ...importModal,
                    endSecs: Math.min(
                      importModal.preview.duration_secs,
                      Math.max(importModal.startSecs + 0.05, t)
                    ),
                  });
                }
              }}
              onMouseUp={() =>
                setImportModal({ ...importModal, draggingHandle: null })
              }
            >
              {importModal.preview.waveform_peaks.map((pk, idx) => {
                const frac = idx / importModal.preview.waveform_peaks.length;
                const sFrac =
                  importModal.startSecs / importModal.preview.duration_secs;
                const eFrac =
                  importModal.endSecs / importModal.preview.duration_secs;
                const inRange = frac >= sFrac && frac <= eFrac;
                return (
                  <div
                    key={idx}
                    style={{
                      flex: 1,
                      height: `${Math.max(10, pk * 84)}%`,
                      borderRadius: "2px",
                      background: inRange
                        ? accents[importModal.color_index % accents.length]
                        : "#373c4a",
                    }}
                  />
                );
              })}
            </div>

            <div className="slider-row">
              <div className="slider-label">
                <span>Start</span>
                <span>{formatDuration(importModal.startSecs, true)}</span>
              </div>
              <input
                type="range"
                min={0}
                max={Math.max(0.05, importModal.endSecs - 0.05)}
                step={0.01}
                value={importModal.startSecs}
                onChange={(e) =>
                  setImportModal({
                    ...importModal,
                    startSecs: parseFloat(e.target.value),
                  })
                }
              />
            </div>

            <div className="slider-row">
              <div className="slider-label">
                <span>End</span>
                <span>{formatDuration(importModal.endSecs, true)}</span>
              </div>
              <input
                type="range"
                min={Math.min(
                  importModal.preview.duration_secs,
                  importModal.startSecs + 0.05
                )}
                max={importModal.preview.duration_secs}
                step={0.01}
                value={importModal.endSecs}
                onChange={(e) =>
                  setImportModal({
                    ...importModal,
                    endSecs: parseFloat(e.target.value),
                  })
                }
              />
            </div>

            {importModal.error && (
              <div style={{ color: "var(--danger)", fontSize: "12px" }}>
                {importModal.error}
              </div>
            )}

            <div
              style={{
                display: "flex",
                justifyContent: "space-between",
                marginTop: "6px",
              }}
            >
              {activeMap["__preview__"] ? (
                <button
                  className="btn"
                  onClick={() => invoke("stop_preview")}
                >
                  ■ Stop Preview
                </button>
              ) : (
                <button
                  className="btn"
                  onClick={() =>
                    invoke("preview_trim_range", {
                      importId: importModal.preview.import_id,
                      startSecs: importModal.startSecs,
                      endSecs: importModal.endSecs,
                    })
                  }
                >
                  ▶ Preview Selection
                </button>
              )}

              <div style={{ display: "flex", gap: "8px" }}>
                <button
                  className="btn"
                  onClick={() => {
                    invoke("discard_import", {
                      importId: importModal.preview.import_id,
                    });
                    setImportModal(null);
                  }}
                >
                  Cancel
                </button>
                <button
                  className="btn btn-primary"
                  onClick={async () => {
                    try {
                      await invoke("save_imported_clip", {
                        importId: importModal.preview.import_id,
                        name: importModal.name,
                        colorIndex: importModal.color_index,
                        tags: importModal.tags,
                        startSecs: importModal.startSecs,
                        endSecs: importModal.endSecs,
                        replacingClipId: importModal.replacingClipId,
                      });
                      setImportModal(null);
                    } catch (err) {
                      setImportModal({ ...importModal, error: String(err) });
                    }
                  }}
                >
                  Save Clip
                </button>
              </div>
            </div>
          </div>
        </div>
      )}

      {draggingFile && (
        <div className="drop-overlay">Drop audio file to add &amp; trim</div>
      )}
    </div>
  );
}
