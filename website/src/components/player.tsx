import {useCallback, useEffect, useRef, useState} from 'react';
import type {ReactNode, RefObject} from 'react';

/** Whether the reader asked for reduced motion; `true` until the browser has said, so the server
 * render and a reader with reduced motion both get the final frame. */
export function useReducedMotion(): boolean {
  const [reduced, setReduced] = useState(true);
  useEffect(() => {
    const query = window.matchMedia?.('(prefers-reduced-motion: reduce)');
    setReduced(query?.matches ?? false);
    if (!query) return undefined;
    const changed = (event: MediaQueryListEvent): void => setReduced(event.matches);
    query.addEventListener('change', changed);
    return () => query.removeEventListener('change', changed);
  }, []);
  return reduced;
}

export interface Player {
  frame: number;
  frames: number;
  playing: boolean;
  /** Motion is off: the player shows the final frame and does not play. */
  reduced: boolean;
  play: () => void;
  pause: () => void;
  step: (by: number) => void;
  seek: (frame: number) => void;
  ref: RefObject<HTMLElement | null>;
}

/**
 * Frames 0 to `frames` - 1, one every `interval` ms on a requestAnimationFrame loop. The server
 * render shows the final frame. In the browser, without reduced motion, the player goes to frame 0
 * and starts once its element is in view; with reduced motion it stays on the final frame and
 * only the step controls move it.
 */
export function usePlayer(frames: number, interval = 900): Player {
  const last = Math.max(0, frames - 1);
  const reduced = useReducedMotion();
  const [frame, setFrame] = useState(last);
  const [playing, setPlaying] = useState(false);
  const ref = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (reduced) {
      setPlaying(false);
      setFrame(last);
      return undefined;
    }
    setFrame(0);
    const target = ref.current;
    if (!target || !('IntersectionObserver' in window)) {
      setPlaying(true);
      return undefined;
    }
    const observer = new IntersectionObserver((records) => {
      if (records.some((record) => record.isIntersecting)) {
        observer.disconnect();
        setPlaying(true);
      }
    }, {threshold: 0.3});
    observer.observe(target);
    return () => observer.disconnect();
  }, [reduced, last]);

  useEffect(() => {
    if (!playing || reduced) return undefined;
    let handle = 0;
    let since = performance.now();
    const tick = (now: number): void => {
      if (now - since >= interval) {
        since = now;
        setFrame((current) => {
          if (current >= last) {
            setPlaying(false);
            return current;
          }
          return current + 1;
        });
      }
      handle = window.requestAnimationFrame(tick);
    };
    handle = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(handle);
  }, [playing, reduced, interval, last]);

  const play = useCallback(() => {
    if (reduced) return;
    setFrame((current) => (current >= last ? 0 : current));
    setPlaying(true);
  }, [reduced, last]);
  const pause = useCallback(() => setPlaying(false), []);
  const step = useCallback((by: number) => {
    setPlaying(false);
    setFrame((current) => Math.min(last, Math.max(0, current + by)));
  }, [last]);
  const seek = useCallback((to: number) => {
    setPlaying(false);
    setFrame(Math.min(last, Math.max(0, to)));
  }, [last]);

  return {frame, frames, playing, reduced, play, pause, step, seek, ref};
}

/** Back, play or pause, step, and where the player stands. */
export function Controls({player, label}: {player: Player; label: ReactNode}): ReactNode {
  const {frame, frames, playing, reduced} = player;
  return (
    <div className="gatter-controls">
      <button type="button" onClick={() => player.step(-1)} disabled={frame === 0} aria-label="Step back">
        ◀ Back
      </button>
      {playing ? (
        <button type="button" onClick={player.pause} aria-label="Pause">
          ❚❚ Pause
        </button>
      ) : (
        <button
          type="button"
          onClick={player.play}
          disabled={reduced}
          aria-label="Play"
          title={reduced ? 'Motion is off: your system asks for reduced motion' : undefined}>
          ▶ Play
        </button>
      )}
      <button type="button" onClick={() => player.step(1)} disabled={frame >= frames - 1} aria-label="Step forward">
        Step ▶
      </button>
      <span className="gatter-controls__label" aria-live="polite">
        {label}
      </span>
    </div>
  );
}

/** The class of a value's colour: true, false, unknown, absent, or any other value. */
export function valueClass(value: string | undefined): string {
  switch (value) {
    case 'true':
    case 'success':
      return 'gatter-v--true';
    case 'false':
    case 'failure':
      return 'gatter-v--false';
    case 'unknown':
    case 'running':
      return 'gatter-v--unknown';
    case 'absent':
    case undefined:
      return 'gatter-v--absent';
    default:
      return 'gatter-v--value';
  }
}

/** `count` and `noun`, the noun plural unless the count is 1: "1 new state", "2 new states". */
export function count(n: number, noun: string, plural = `${noun}s`): string {
  return `${n} ${n === 1 ? noun : plural}`;
}
