import React, { useEffect, useState } from "react";
import ReactDOM from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import splashImg from "./assets/splash.jpg";

// Configurable splash screen timings (in milliseconds)
const SPLASH_TOTAL_MS = 3000;
const SPLASH_FADE_IN_MS = 500;
const SPLASH_FADE_OUT_MS = 500;

function SplashApp() {
  const [phase, setPhase] = useState<"init" | "in" | "out">("init");

  useEffect(() => {
    const raf = requestAnimationFrame(() => {
      setPhase("in");
    });

    const fadeOutAt = Math.max(SPLASH_FADE_IN_MS, SPLASH_TOTAL_MS - SPLASH_FADE_OUT_MS);
    const fadeOutTimer = window.setTimeout(() => {
      setPhase("out");
      invoke("show_main_window").catch(() => {});
    }, fadeOutAt);

    const closeTimer = window.setTimeout(() => {
      getCurrentWindow().close().catch(() => {});
    }, SPLASH_TOTAL_MS);

    return () => {
      cancelAnimationFrame(raf);
      window.clearTimeout(fadeOutTimer);
      window.clearTimeout(closeTimer);
    };
  }, []);

  const isVisible = phase === "in";
  const durationMs = phase === "out" ? SPLASH_FADE_OUT_MS : SPLASH_FADE_IN_MS;

  return (
    <div
      style={{
        width: "100vw",
        height: "100vh",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        background: "transparent",
        userSelect: "none",
      }}
    >
      <div
        style={{
          width: "416px",
          height: "416px",
          borderRadius: "28px",
          overflow: "hidden",
          border: "1.5px solid rgba(255, 255, 255, 0.14)",
          boxShadow:
            "0 20px 52px rgba(0, 0, 0, 0.72), 0 0 32px rgba(34, 211, 238, 0.22)",
          opacity: isVisible ? 1 : 0,
          transform:
            phase === "init"
              ? "scale(0.95)"
              : phase === "in"
              ? "scale(1)"
              : "scale(1.02)",
          transition: `opacity ${durationMs}ms cubic-bezier(0.22, 1, 0.36, 1), transform ${durationMs}ms cubic-bezier(0.22, 1, 0.36, 1)`,
        }}
      >
        <img
          src={splashImg}
          alt="Ajaira FM"
          draggable={false}
          style={{
            width: "100%",
            height: "100%",
            objectFit: "cover",
            display: "block",
          }}
        />
      </div>
    </div>
  );
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <SplashApp />
  </React.StrictMode>
);
