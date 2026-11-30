import {useMemo, useState} from 'react';
import type {ReactNode} from 'react';
import {Controls, count, usePlayer, valueClass} from './player';
import {Bounds, fitted} from './bounds';
import './gatter.css';

interface Step {
  from: number;
  to: number;
  inputs: string[];
}

export interface ExploreData {
  format: 'gatter-docs-explore/1';
  source: string;
  composite: string;
  bound: number;
  complete: boolean;
  inputs: string[];
  stateful: string[];
  combinations: number;
  states: Array<{id: number; level: number; values: string[]}>;
  edges: Array<{from: number; to: number; inputs: string[][]}>;
  properties: Array<{name: string; summary: string; verdict: 'holds' | 'fails'; trace?: Step[]}>;
}

const COLUMN = 210;
const NODE_W = 150;
const LINE = 15;
const GAP = 26;
const MARGIN = 28;
const TOP = 34;

function spell(names: string[], values: string[]): string {
  return names.map((name, index) => `${name}=${values[index]}`).join(' ');
}

/**
 * The exhaustive exploration of an example: the reached states appear level by level, the
 * transitions as edges, and at the end the shortest failing trace of the chosen property is drawn
 * over the graph. The data are `gatter-docs generate`'s, walked with the kernel's evaluation and
 * held to `gatter-explore`'s result.
 */
export default function ExploreGraph({data, src, title}: {data: ExploreData; src: string; title?: string}): ReactNode {
  const levels = Math.max(...data.states.map((state) => state.level));
  // Frames: one per level, one with every edge, one with the trace.
  const player = usePlayer(levels + 3, 1100);
  const failing = data.properties.findIndex((property) => property.verdict === 'fails');
  const [chosen, setChosen] = useState(failing >= 0 ? failing : 0);
  const property = data.properties[chosen];
  const nodeH = 10 + Math.max(1, data.stateful.length) * LINE;

  const geometry = useMemo(() => {
    const columns = new Map<number, number[]>();
    for (const state of data.states) columns.set(state.level, [...(columns.get(state.level) ?? []), state.id]);
    const tallest = Math.max(...[...columns.values()].map((ids) => ids.length));
    const height = TOP + tallest * nodeH + (tallest - 1) * GAP + MARGIN + 30;
    const place = new Map<number, {x: number; y: number}>();
    for (const [level, ids] of columns) {
      const columnHeight = ids.length * nodeH + (ids.length - 1) * GAP;
      ids.forEach((id, index) => place.set(id, {x: MARGIN + level * COLUMN, y: TOP + (tallest * nodeH + (tallest - 1) * GAP - columnHeight) / 2 + index * (nodeH + GAP)}));
    }
    // The view box holds every level label, node, text and edge, with the curves' reach.
    const bounds = new Bounds();
    for (let index = 0; index <= levels; index += 1) bounds.text(MARGIN + index * COLUMN, 18, `level ${index}`.length);
    for (const state of data.states) {
      const {x, y} = place.get(state.id)!;
      bounds.rect(x, y, NODE_W, nodeH);
      bounds.text(x, y - 6, '✕ fails here'.length);
      if (data.stateful.length === 0) bounds.text(x + 10, y + 17, 'no state'.length);
      data.stateful.forEach((name, index) => bounds.text(x + 10, y + 17 + index * LINE, `${name} ${state.values[index]}`.length));
    }
    for (const edge of data.edges) {
      const a = place.get(edge.from)!;
      const b = place.get(edge.to)!;
      if (edge.from === edge.to) bounds.point(a.x + NODE_W + 6, a.y - 22);
      else if (b.x === a.x) bounds.point(a.x + NODE_W + 40, a.y);
      else if (b.x < a.x) bounds.point(a.x, Math.max(a.y, b.y) + nodeH + 6 + 34);
    }
    return {view: bounds.box(), height, place};
  }, [data, levels, nodeH]);

  const frame = player.frame;
  const showTrace = frame >= levels + 2;
  const trace = showTrace ? property?.trace ?? [] : [];
  const onTrace = (from: number, to: number): boolean => trace.some((step) => step.from === from && step.to === to);
  const lastStep = trace[trace.length - 1];
  const level = (id: number): number => data.states[id]?.level ?? 0;
  const stateShown = (id: number): boolean => level(id) <= frame;
  // An edge appears once both its ends are shown; a self-loop with its state.
  const edgeShown = (from: number, to: number): boolean => stateShown(from) && stateShown(to);

  const edgePath = (from: number, to: number): string => {
    const a = geometry.place.get(from)!;
    const b = geometry.place.get(to)!;
    if (from === to) {
      const x = a.x + NODE_W - 24;
      return `M${x},${a.y} c0,-22 30,-22 30,0`;
    }
    if (b.x > a.x) {
      const x1 = a.x + NODE_W;
      const y1 = a.y + nodeH / 2;
      const x2 = b.x - 6;
      const y2 = b.y + nodeH / 2;
      const middle = (x1 + x2) / 2;
      return `M${x1},${y1} C${middle},${y1} ${middle},${y2} ${x2},${y2}`;
    }
    if (b.x === a.x) {
      const x = a.x + NODE_W;
      const y1 = a.y + nodeH * 0.7;
      const y2 = b.y + nodeH * 0.3;
      return `M${x},${y1} C${x + 40},${y1} ${x + 40},${y2} ${x + 6},${y2}`;
    }
    const x1 = a.x + NODE_W / 2;
    const y1 = a.y + nodeH;
    const x2 = b.x + NODE_W / 2;
    const y2 = b.y + nodeH + 6;
    const dip = Math.max(y1, y2) + 34;
    return `M${x1},${y1} C${x1},${dip} ${x2},${dip} ${x2},${y2}`;
  };

  const label = frame <= levels ? `level ${frame}: ${count(data.states.filter((state) => state.level === frame).length, 'new state')}` : showTrace ? (property?.trace ? `${property.name}: the shortest failing trace` : `${property?.name} holds`) : 'every transition';

  return (
    <figure className="gatter-animation gatter-explore" data-gatter-animation="explore" data-src={src} ref={player.ref} aria-label={`The exploration of ${data.composite}`}>
      <div className="gatter-animation__head">
        <p className="gatter-animation__title">{title ?? `${data.composite}: the reachable states, level by level`}</p>
        <code>{data.source}</code>
      </div>
      <p className="gatter-animation__caption">
        {count(data.states.length, 'state')} reached within the bound {data.bound}, {data.complete ? 'complete' : 'cut by the bound'}; {count(data.combinations, 'input combination')} per tick ({data.inputs.join(', ')}).
      </p>
      <div className="gatter-tabs" role="group" aria-label="Properties">
        {data.properties.map((item, index) => (
          <button key={item.name} type="button" aria-pressed={index === chosen} onClick={() => { setChosen(index); player.seek(levels + 2); }} title={item.summary}>
            {item.name} <span className={`gatter-chip ${item.verdict === 'holds' ? 'gatter-v--true' : 'gatter-v--false'}`}>{item.verdict}</span>
          </button>
        ))}
      </div>
      <div className="gatter-animation__scroll">
        <svg {...fitted(geometry.view)} role="img" aria-label={label}>
          <defs>
            <marker id={`gatter-arrow-${data.composite}`} viewBox="0 0 10 10" refX="8" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
              <path className="gatter-arrow" d="M0,0 L10,5 L0,10 z" />
            </marker>
            <marker id={`gatter-arrow-trace-${data.composite}`} viewBox="0 0 10 10" refX="8" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
              <path className="gatter-arrow--trace" d="M0,0 L10,5 L0,10 z" />
            </marker>
          </defs>
          {Array.from({length: levels + 1}, (_, index) => (
            <text key={index} className={`gatter-level-label ${index <= frame ? '' : 'gatter-hidden'}`} x={MARGIN + index * COLUMN} y={18}>level {index}</text>
          ))}
          {data.edges.map((edge) => {
            // An edge, its arrowhead included, is not drawn until both its ends are shown.
            if (!edgeShown(edge.from, edge.to)) return null;
            const traced = onTrace(edge.from, edge.to);
            return (
              <path
                key={`${edge.from}-${edge.to}`}
                className={['gatter-edge', traced && 'gatter-edge--trace'].filter(Boolean).join(' ')}
                d={edgePath(edge.from, edge.to)}
                markerEnd={`url(#gatter-arrow${traced ? '-trace' : ''}-${data.composite})`}>
                <title>{`${edge.inputs.length} of ${count(data.combinations, 'input combination')}, for example ${spell(data.inputs, edge.inputs[0])}`}</title>
              </path>
            );
          })}
          {data.states.map((state) => {
            const place = geometry.place.get(state.id)!;
            const traced = trace.some((step) => step.from === state.id || step.to === state.id);
            return (
              <g key={state.id} className={stateShown(state.id) ? '' : 'gatter-hidden'}>
                <rect className={['gatter-node', state.id === 0 && 'gatter-node--initial', traced && 'gatter-node--trace'].filter(Boolean).join(' ')} x={place.x} y={place.y} width={NODE_W} height={nodeH} rx={8} />
                {data.stateful.map((name, index) => (
                  <text key={name} x={place.x + 10} y={place.y + 17 + index * LINE}>
                    <tspan className="gatter-muted">{name} </tspan>
                    <tspan className={`gatter-wire-label ${valueClass(state.values[index])}`}>{state.values[index]}</tspan>
                  </text>
                ))}
                {data.stateful.length === 0 && <text className="gatter-muted" x={place.x + 10} y={place.y + 17}>no state</text>}
              </g>
            );
          })}
          {showTrace && lastStep && (
            <text className="gatter-wire-label gatter-v--false" x={geometry.place.get(lastStep.from)!.x} y={geometry.place.get(lastStep.from)!.y - 6}>
              ✕ fails here
            </text>
          )}
        </svg>
      </div>
      {showTrace && property && (
        <div className="gatter-trace">
          <strong>{property.name}</strong>: {property.summary}{' '}
          {property.trace ? (
            <>The shortest failing trace, from the initial state:{' '}
              <ol>
                {property.trace.map((step, index) => (
                  <li key={index}>
                    <code>{spell(data.inputs, step.inputs)}</code>
                    {index === property.trace!.length - 1 ? ' — the property fails at this tick' : ''}
                  </li>
                ))}
              </ol>
            </>
          ) : (
            'It holds on every explored tick.'
          )}
        </div>
      )}
      <Controls player={player} label={label} />
    </figure>
  );
}
