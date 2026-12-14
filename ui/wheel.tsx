import React, { useEffect, useMemo, useRef, useState } from "react";
import ReactDOM from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Bell,
  Music,
  Speaker,
  Volume2,
  Zap,
} from "lucide-react";
import {
  FullStateDto,
  ThemeOption,
  themeAccents,
} from "./types";

const SLICES = 8;
const SIZE = 480;
const CX = SIZE / 2;
const CY = SIZE / 2;
const OUTER_R = 216;
const DIAL_INNER_R = 196;
const WEDGE_OUTER_R = 190;
const INNER_R = 72;

function polar(r: number, deg: number) {
  const rad = ((deg - 90) * Math.PI) / 180;
  return { x: CX + r * Math.cos(rad), y: CY + r * Math.sin(rad) };
}

function wedgePath(rIn: number, rOut: number, startDeg: number, endDeg: number) {
  const p1 = polar(rOut, startDeg);
  const p2 = polar(rOut, endDeg);
  const p3 = polar(rIn, endDeg);
  const p4 = polar(rIn, startDeg);
  const large = endDeg - startDeg > 180 ? 1 : 0;
  return [
    `M ${p1.x} ${p1.y}`,
    `A ${rOut} ${rOut} 0 ${large} 1 ${p2.x} ${p2.y}`,
    `L ${p3.x} ${p3.y}`,
    `A ${rIn} ${rIn} 0 ${large} 0 ${p4.x} ${p4.y}`,
    "Z",
  ].join(" ");
}

function arcPath(r: number, startDeg: number, endDeg: number) {
  const p1 = polar(r, startDeg);
  const p2 = polar(r, endDeg);
  const large = endDeg - startDeg > 180 ? 1 : 0;
  return `M ${p1.x} ${p1.y} A ${r} ${r} 0 ${large} 1 ${p2.x} ${p2.y}`;
}

function truncate(s: string, max: number) {
  return s.length > max ? `${s.slice(0, max - 1).trimEnd()}…` : s;
}

function WheelApp() {
  const [state, setState] = useState<FullStateDto | null>(null);
  const [page, setPage] = useState(0);
  const [catIdx, setCatIdx] = useState<number>(-1); // -1 = All Clips
  const [hoveredSlice, setHoveredSlice] = useState<number | null>(null);
  const [hoverHub, setHoverHub] = useState(false);

  const [searchMode, setSearchMode] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [searchSelected, setSearchSelected] = useState(0);
  const searchInputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    invoke<FullStateDto>("get_state").then(setState);
    const u1 = listen<FullStateDto>("state-updated", (e) => setState(e.payload));
    const u2 = listen<boolean>("wheel-toggled", (e) => {
      if (e.payload) {
        setSearchMode(false);
        setSearchQuery("");
        setSearchSelected(0);
        setHoveredSlice(null);
      }
    });
    const onBlur = () => invoke("hide_wheel");
    window.addEventListener("blur", onBlur);
    return () => {
      u1.then((f) => f());
      u2.then((f) => f());
      window.removeEventListener("blur", onBlur);
    };
  }, []);

  useEffect(() => {
    if (searchMode) {
      setTimeout(() => searchInputRef.current?.focus(), 10);
    }
  }, [searchMode]);

  const activeCategory = useMemo(() => {
    if (!state || catIdx < 0 || catIdx >= state.categories.length) return null;
    return state.categories[catIdx];
  }, [state, catIdx]);

  const filtered = useMemo(() => {
    if (!state) return [];
    if (!activeCategory) return state.clips;
    const target = activeCategory.toLowerCase();
    return state.clips.filter((c) => {
      const nonEmpty = c.tags.filter((t) => t.trim().length > 0);
      if (target === "uncategorized") return nonEmpty.length === 0;
      return nonEmpty.some((t) => t.trim().toLowerCase() === target);
    });
  }, [state, activeCategory]);

  const totalPages = Math.max(1, Math.ceil(filtered.length / SLICES));
  const safePage = page >= totalPages ? 0 : page;
  const pageClips = filtered.slice(safePage * SLICES, (safePage + 1) * SLICES);

  const searchMatches = useMemo(() => {
    if (!state) return [];
    const q = searchQuery.trim().toLowerCase();
    return state.clips
      .filter(
        (c) =>
          !q ||
          c.name.toLowerCase().includes(q) ||
          c.tags.some((t) => t.toLowerCase().includes(q))
      )
      .slice(0, 8);
  }, [state, searchQuery]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (searchMode) {
        if (e.key === "Escape") {
          e.preventDefault();
          setSearchMode(false);
          setSearchQuery("");
        } else if (e.key === "ArrowDown") {
          e.preventDefault();
          if (searchMatches.length > 0) {
            setSearchSelected((i) => (i + 1) % searchMatches.length);
          }
        } else if (e.key === "ArrowUp") {
          e.preventDefault();
          if (searchMatches.length > 0) {
            setSearchSelected(
              (i) => (i - 1 + searchMatches.length) % searchMatches.length
            );
          }
        } else if (e.key === "Enter") {
          e.preventDefault();
          const chosen = searchMatches[searchSelected];
          if (chosen) {
            invoke("play_clip", { id: chosen.id });
            setSearchMode(false);
            setSearchQuery("");
            invoke("hide_wheel");
          }
        }
        return;
      }

      if (e.key === "Escape") {
        invoke("hide_wheel");
      } else if (e.key.toLowerCase() === "q") {
        e.preventDefault();
        setSearchMode(true);
        setSearchQuery("");
        setSearchSelected(0);
      } else if (e.key.toLowerCase() === "a" || e.key === "ArrowLeft") {
        setPage((p) => (p === 0 ? totalPages - 1 : p - 1));
      } else if (e.key.toLowerCase() === "d" || e.key === "ArrowRight") {
        setPage((p) => (p + 1) % totalPages);
      } else if (e.key === "Tab" || e.key === "ArrowDown") {
        e.preventDefault();
        setPage(0);
        setCatIdx((i) => {
          const len = state?.categories.length ?? 0;
          if (len === 0) return -1;
          return i + 1 >= len ? -1 : i + 1;
        });
      } else if (e.key >= "1" && e.key <= "8") {
        const idx = parseInt(e.key, 10) - 1;
        const clip = pageClips[idx];
        if (clip) {
          invoke("play_clip", { id: clip.id });
          invoke("hide_wheel");
        }
      }
    };

    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [searchMode, searchMatches, searchSelected, totalPages, pageClips, state]);

  if (!state) return null;

  const theme: ThemeOption = state.io.theme;
  const accents = themeAccents(theme);
  const primary = accents[0];
  const isNeon = theme === "NeonCyber";
  const isSynth = theme === "TactileSynth";

  const bgRing =
    theme === "BroadcastMidnight"
      ? "rgba(13, 15, 20, 0.88)"
      : theme === "TactileSynth"
      ? "rgba(28, 28, 31, 0.92)"
      : theme === "NeonCyber"
      ? "rgba(9, 11, 18, 0.84)"
      : "rgba(12, 13, 18, 0.86)";

  const sliceFill =
    theme === "BroadcastMidnight"
      ? "rgba(23, 26, 34, 0.92)"
      : theme === "TactileSynth"
      ? "rgba(38, 38, 43, 0.94)"
      : theme === "NeonCyber"
      ? "rgba(19, 23, 38, 0.88)"
      : "rgba(27, 29, 38, 0.9)";

  return (
    <div
      style={{
        width: "100vw",
        height: "100vh",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        background: "transparent",
        fontFamily: isSynth
          ? "'JetBrains Mono', monospace"
          : "'Inter', system-ui, sans-serif",
      }}
      onWheel={(e) => {
        if (searchMode) return;
        if (e.deltaY > 0) setPage((p) => (p + 1) % totalPages);
        else setPage((p) => (p === 0 ? totalPages - 1 : p - 1));
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        invoke("hide_wheel");
      }}
      onClick={(e) => {
        if (e.target === e.currentTarget) {
          invoke("hide_wheel");
        }
      }}
    >
      {searchMode ? (
        <div
          style={{
            width: "350px",
            background: "rgba(17, 20, 29, 0.95)",
            backdropFilter: "blur(14px)",
            border: `1.5px solid ${primary}`,
            borderRadius: "16px",
            padding: "16px",
            boxShadow: `0 0 32px ${primary}44, 0 18px 40px rgba(0,0,0,0.7)`,
            color: "#F3F4F6",
          }}
        >
          <div
            style={{
              display: "flex",
              justifyContent: "space-between",
              alignItems: "center",
              marginBottom: "10px",
            }}
          >
            <span style={{ fontWeight: 700, fontSize: "13.5px" }}>
              Quick Search
            </span>
            <span style={{ fontSize: "11px", color: "#94A3B8" }}>
              Esc: Wheel • Enter: Play
            </span>
          </div>
          <input
            ref={searchInputRef}
            value={searchQuery}
            onChange={(e) => {
              setSearchQuery(e.target.value);
              setSearchSelected(0);
            }}
            placeholder="Type clip name or tag..."
            style={{
              width: "100%",
              boxSizing: "border-box",
              height: "34px",
              padding: "0 10px",
              borderRadius: "8px",
              border: `1px solid ${primary}88`,
              background: "rgba(10, 12, 18, 0.9)",
              color: "#fff",
              fontSize: "13px",
              outline: "none",
              marginBottom: "10px",
            }}
          />
          <div style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
            {searchMatches.length === 0 ? (
              <div style={{ fontSize: "12px", color: "#94A3B8" }}>
                No matching clips
              </div>
            ) : (
              searchMatches.map((c, idx) => {
                const sel = idx === searchSelected;
                const accent = accents[c.color_index % accents.length];
                return (
                  <button
                    key={c.id}
                    onClick={() => {
                      invoke("play_clip", { id: c.id });
                      setSearchMode(false);
                      setSearchQuery("");
                      invoke("hide_wheel");
                    }}
                    style={{
                      display: "flex",
                      justifyContent: "space-between",
                      alignItems: "center",
                      padding: "7px 10px",
                      borderRadius: "8px",
                      border: sel
                        ? `1px solid ${accent}`
                        : "1px solid transparent",
                      background: sel ? `${accent}28` : "transparent",
                      color: sel ? "#fff" : "#E5E7EB",
                      fontSize: "12.5px",
                      cursor: "pointer",
                      textAlign: "left",
                    }}
                  >
                    <span>{c.name}</span>
                    {c.tags[0] && (
                      <span
                        style={{
                          fontSize: "10.5px",
                          color: sel ? accent : "#94A3B8",
                        }}
                      >
                        {c.tags[0]}
                      </span>
                    )}
                  </button>
                );
              })
            )}
          </div>
        </div>
      ) : (
        <svg
          width={SIZE}
          height={SIZE}
          viewBox={`0 0 ${SIZE} ${SIZE}`}
          onClick={(e) => {
            if (e.target === e.currentTarget) {
              invoke("hide_wheel");
            }
          }}
        >
          <defs>
            <filter id="neon-bloom" x="-30%" y="-30%" width="160%" height="160%">
              <feGaussianBlur stdDeviation="5" result="blur" />
              <feMerge>
                <feMergeNode in="blur" />
                <feMergeNode in="SourceGraphic" />
              </feMerge>
            </filter>
            <radialGradient id="hub-grad" cx="50%" cy="50%" r="50%">
              <stop offset="0%" stopColor="rgba(30, 34, 46, 0.96)" />
              <stop offset="100%" stopColor="rgba(14, 16, 23, 0.98)" />
            </radialGradient>
          </defs>

          {/* Outer Chassis Circle */}
          <circle
            cx={CX}
            cy={CY}
            r={OUTER_R + 4}
            fill={bgRing}
            stroke={isNeon ? "#22D3EE" : "rgba(255,255,255,0.12)"}
            strokeWidth={isNeon ? 2 : 1.5}
            filter={isNeon ? "url(#neon-bloom)" : undefined}
          />
          {isNeon && (
            <circle
              cx={CX}
              cy={CY}
              r={DIAL_INNER_R + 3}
              fill="none"
              stroke="#EC4899"
              strokeWidth={1.5}
              opacity={0.85}
              filter="url(#neon-bloom)"
            />
          )}

          {/* 72 Precision Dial Ticks */}
          {Array.from({ length: 72 }).map((_, t) => {
            const deg = t * 5;
            const isMajor = t % 9 === 0;
            const p1 = polar(
              isMajor ? DIAL_INNER_R + 2 : DIAL_INNER_R + 5,
              deg
            );
            const p2 = polar(OUTER_R - 5, deg);
            return (
              <line
                key={t}
                x1={p1.x}
                y1={p1.y}
                x2={p2.x}
                y2={p2.y}
                stroke={
                  isNeon
                    ? "rgba(34, 211, 238, 0.35)"
                    : "rgba(148, 163, 184, 0.28)"
                }
                strokeWidth={isMajor ? 1.4 : 1}
              />
            );
          })}

          {/* 8 Radial Wedges */}
          {Array.from({ length: SLICES }).map((_, i) => {
            const step = 360 / SLICES;
            const gap = 2.2;
            const startDeg = i * step + gap;
            const endDeg = (i + 1) * step - gap;
            const midDeg = (startDeg + endDeg) / 2;
            const clip = pageClips[i];
            const isHov = hoveredSlice === i && Boolean(clip);
            const accent = clip
              ? accents[clip.color_index % accents.length]
              : "#374151";
            const labelPt = polar((INNER_R + WEDGE_OUTER_R) * 0.51, midDeg);

            const IconComp =
              i % 4 === 0
                ? Volume2
                : i % 4 === 1
                ? Music
                : i % 4 === 2
                ? Bell
                : Zap;

            return (
              <g
                key={i}
                style={{ cursor: clip ? "pointer" : "default" }}
                onMouseEnter={() => setHoveredSlice(i)}
                onMouseLeave={() => setHoveredSlice(null)}
                onClick={() => {
                  if (clip) {
                    invoke("play_clip", { id: clip.id });
                    invoke("hide_wheel");
                  }
                }}
              >
                <path
                  d={wedgePath(INNER_R + 6, WEDGE_OUTER_R, startDeg, endDeg)}
                  fill={isHov ? `${primary}36` : sliceFill}
                  stroke={
                    isHov
                      ? primary
                      : isNeon && clip
                      ? "rgba(34, 211, 238, 0.45)"
                      : "rgba(255, 255, 255, 0.1)"
                  }
                  strokeWidth={isHov ? 2 : 1}
                  filter={isHov ? "url(#neon-bloom)" : undefined}
                />

                {clip && !isNeon && (
                  <path
                    d={arcPath(OUTER_R - 2, startDeg + 1, endDeg - 1)}
                    fill="none"
                    stroke={isHov ? primary : accent}
                    strokeWidth={isHov ? 4 : 2.8}
                    strokeLinecap="round"
                    filter={isHov ? "url(#neon-bloom)" : undefined}
                  />
                )}

                {clip && (
                  <g transform={`translate(${labelPt.x}, ${labelPt.y})`}>
                    {isNeon && (
                      <foreignObject x={-10} y={-28} width={20} height={20}>
                        <div
                          style={{
                            display: "flex",
                            justifyContent: "center",
                            color: isHov ? "#EC4899" : "#22D3EE",
                          }}
                        >
                          <IconComp size={16} />
                        </div>
                      </foreignObject>
                    )}
                    <text
                      x={0}
                      y={isNeon ? 4 : -4}
                      textAnchor="middle"
                      fill={isHov ? "#FFFFFF" : "#F3F4F6"}
                      fontSize={isSynth ? 11 : 12}
                      fontWeight={600}
                    >
                      {truncate(
                        isSynth ? clip.name.toUpperCase() : clip.name,
                        13
                      )}
                    </text>
                    <text
                      x={0}
                      y={isNeon ? 19 : 13}
                      textAnchor="middle"
                      fill={isHov ? primary : "#94A3B8"}
                      fontSize={10}
                      fontFamily="'JetBrains Mono', monospace"
                    >
                      [{i + 1}]
                    </text>
                  </g>
                )}
              </g>
            );
          })}

          {/* Center Hub */}
          <g
            style={{ cursor: "pointer" }}
            onMouseEnter={() => setHoverHub(true)}
            onMouseLeave={() => setHoverHub(false)}
            onClick={() => {
              invoke("stop_all");
              invoke("hide_wheel");
            }}
          >
            <circle
              cx={CX}
              cy={CY}
              r={INNER_R}
              fill="url(#hub-grad)"
              stroke={hoverHub ? "#EF4444" : primary}
              strokeWidth={2}
              filter={isNeon || hoverHub ? "url(#neon-bloom)" : undefined}
            />
            <circle
              cx={CX}
              cy={CY}
              r={INNER_R - 5}
              fill="none"
              stroke="rgba(255,255,255,0.12)"
              strokeWidth={1}
            />
            {hoverHub ? (
              <>
                <text
                  x={CX}
                  y={CY - 4}
                  textAnchor="middle"
                  fill="#EF4444"
                  fontSize={13}
                  fontWeight={700}
                >
                  Stop All
                </text>
                <text
                  x={CX}
                  y={CY + 14}
                  textAnchor="middle"
                  fill="#94A3B8"
                  fontSize={10}
                >
                  Click to silence
                </text>
              </>
            ) : (
              <>
                <text
                  x={CX}
                  y={CY - 8}
                  textAnchor="middle"
                  fill={isNeon ? "#22D3EE" : "#F3F4F6"}
                  fontSize={isNeon ? 13 : 12}
                  fontWeight={700}
                >
                  {isNeon
                    ? "AJAIRA FM"
                    : truncate(activeCategory ?? "All Clips", 13)}
                </text>
                <text
                  x={CX}
                  y={CY + 11}
                  textAnchor="middle"
                  fill="#94A3B8"
                  fontSize={10.5}
                  fontFamily="'JetBrains Mono', monospace"
                >
                  Page {safePage + 1}/{totalPages}
                </text>
              </>
            )}
          </g>
        </svg>
      )}
    </div>
  );
}

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <WheelApp />
  </React.StrictMode>
);
