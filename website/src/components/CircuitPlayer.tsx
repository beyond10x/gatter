import {useMemo} from 'react';
import type {ReactNode} from 'react';
import {Controls, usePlayer, valueClass} from './player';
import {Bounds, CHAR, fitted} from './bounds';
import './gatter.css';

interface Port {
  name: string;
  type: string;
}

interface Instance {
  name: string;
  kind: string;
  role: 'atom' | 'composite' | 'oracle';
  latency?: number;
  layer: number;
  row: number;
  inputs: Port[];
  outputs: Port[];
}

interface Tick {
  values: Record<string, string>;
  answers?: Record<string, string>;
  state: Record<string, string>;
  next: Record<string, string>;
}

export interface CircuitData {
  format: 'gatter-docs-circuit/1';
  source: string;
  composite: string;
  summary: string;
  layers: number;
  inputs: Port[];
  outputs: Port[];
  instances: Instance[];
  wires: Array<{from: string; to: string}>;
  stateful: Array<{path: string; kind: string; type: string}>;
  scenarios: Array<{name: string; summary?: string; ticks: Tick[]}>;
}

const COLUMN = 200;
const BOX = 132;
const HEAD = 30;
const PORT = 20;
const GAP = 34;
const MARGIN = 24;
const PIN_W = 96;
const PIN_H = 26;
const PIN_GAP = 22;
const STATE_LINE = 14;

interface Box {
  instance: Instance;
  x: number;
  y: number;
  height: number;
  states: Array<{path: string; label: string}>;
}

interface Pin {
  name: string;
  x: number;
  y: number;
  width: number;
}

interface Layout {
  view: {x: number; y: number; width: number; height: number};
  boxes: Box[];
  inputs: Pin[];
  outputs: Pin[];
  ports: Map<string, {x: number; y: number}>;
  /** The y of the route below the circuit of each backward wire, by its index. */
  below: Map<number, number>;
}

/** The states shown under an instance: its own, or those of the atoms inside a nested one. */
function statesOf(instance: Instance, stateful: CircuitData['stateful']): Array<{path: string; label: string}> {
  return stateful
    .filter((unit) => unit.path === instance.name || unit.path.startsWith(`${instance.name}/`))
    .map((unit) => ({path: unit.path, label: unit.path === instance.name ? 'state' : unit.path.slice(instance.name.length + 1)}));
}

function wireEnds(wire: {from: string; to: string}, ports: Map<string, {x: number; y: number}>) {
  return {
    from: ports.get(`${wire.from.includes('.') ? 'out' : 'in'}:${wire.from}`),
    to: ports.get(`${wire.to.includes('.') ? 'in' : 'out'}:${wire.to}`),
  };
}

/** The layout of the circuit, and a view box that holds every box, pin, label and wire. */
function layout(data: CircuitData): Layout {
  const ticks = data.scenarios.flatMap((scenario) => scenario.ticks);
  // The longest text a reference shows over every tick, so no frame of the animation leaves the view.
  const longest = (reference: string): number => Math.max('absent'.length, ...ticks.map((tick) => (tick.values[reference] ?? 'absent').length));
  const stateLine = (label: string, path: string): number =>
    Math.max(0, ...ticks.map((tick) => `${label} ${tick.state[path]} → ${tick.next[path]}`.length));
  const pinWidth = (name: string): number => Math.max(PIN_W, Math.ceil((name.length + 3 + longest(name)) * CHAR) + 20);

  const boxes: Box[] = data.instances.map((instance) => {
    const states = statesOf(instance, data.stateful);
    const ports = Math.max(instance.inputs.length, instance.outputs.length, 1);
    return {instance, x: 0, y: 0, height: HEAD + ports * PORT + 8 + states.length * STATE_LINE + (instance.role === 'oracle' ? STATE_LINE : 0), states};
  });
  const columns = new Map<number, Box[]>();
  for (const box of boxes) {
    const column = columns.get(box.instance.layer) ?? [];
    column.push(box);
    columns.set(box.instance.layer, column);
  }
  const columnHeight = (column: Box[]): number => column.reduce((sum, box) => sum + box.height, 0) + GAP * Math.max(0, column.length - 1);
  const pinsHeight = (count: number): number => count * PIN_H + Math.max(0, count - 1) * PIN_GAP;
  const tallest = Math.max(pinsHeight(data.inputs.length), pinsHeight(data.outputs.length), ...[...columns.values()].map(columnHeight));
  const top = MARGIN + 18;
  const inputWidth = Math.max(PIN_W, ...data.inputs.map((port) => pinWidth(port.name)));
  const left = MARGIN + inputWidth + 40;
  for (const [layer, column] of columns) {
    column.sort((a, b) => a.instance.row - b.instance.row);
    let y = top + (tallest - columnHeight(column)) / 2;
    for (const box of column) {
      box.x = left + (layer - 1) * COLUMN + (COLUMN - BOX) / 2 - 20;
      box.y = y;
      y += box.height + GAP;
    }
  }

  // Every box with its texts: the title, the kind, the ports, the value on each output, the states.
  const bounds = new Bounds();
  let reach = left;
  for (const box of boxes) {
    const {instance} = box;
    bounds.rect(box.x, box.y, BOX, box.height);
    bounds.text(box.x + 8, box.y + 18, instance.name.length);
    bounds.text(box.x + BOX - 8, box.y + 18, instance.kind.length, 'end');
    instance.inputs.forEach((port, index) => bounds.text(box.x + 8, box.y + HEAD + index * PORT + PORT / 2 + 4, port.name.length));
    instance.outputs.forEach((port, index) => {
      const y = box.y + HEAD + index * PORT + PORT / 2;
      bounds.text(box.x + BOX - 8, y + 4, port.name.length, 'end');
      bounds.text(box.x + BOX + 7, y - 5, longest(`${instance.name}.${port.name}`));
      reach = Math.max(reach, box.x + BOX + 7 + longest(`${instance.name}.${port.name}`) * CHAR);
    });
    const portsHeight = Math.max(instance.inputs.length, instance.outputs.length, 1) * PORT;
    box.states.forEach((state, index) => bounds.text(box.x + 8, box.y + HEAD + portsHeight + 14 + index * STATE_LINE, stateLine(state.label, state.path)));
    if (instance.role === 'oracle') {
      const answer = Math.max(...ticks.map((tick) => (tick.answers?.[instance.name] ?? 'absent').length));
      bounds.text(box.x + 8, box.y + HEAD + portsHeight + 14 + box.states.length * STATE_LINE, 'answer '.length + answer);
    }
    reach = Math.max(reach, box.x + BOX);
  }

  // The outputs stand one column after the last instances, and clear of their value labels.
  const outX = Math.max(left + (data.layers - 2) * COLUMN + 10, reach + 24);
  const pins = (ports: Port[], x: number, width: (name: string) => number): Pin[] => {
    let y = top + (tallest - pinsHeight(ports.length)) / 2;
    return ports.map((port) => {
      const pin = {name: port.name, x, y, width: width(port.name)};
      y += PIN_H + PIN_GAP;
      return pin;
    });
  };
  const inputs = pins(data.inputs, MARGIN, () => inputWidth);
  const outputs = pins(data.outputs, outX, pinWidth);
  for (const pin of [...inputs, ...outputs]) {
    bounds.rect(pin.x, pin.y, pin.width, PIN_H);
    bounds.text(pin.x + 10, pin.y + 17, pin.name.length + 3 + longest(pin.name));
  }

  const ports = new Map<string, {x: number; y: number}>();
  for (const pin of inputs) ports.set(`in:${pin.name}`, {x: pin.x + pin.width, y: pin.y + PIN_H / 2});
  for (const pin of outputs) ports.set(`out:${pin.name}`, {x: pin.x, y: pin.y + PIN_H / 2});
  for (const box of boxes) {
    box.instance.inputs.forEach((port, index) => ports.set(`in:${box.instance.name}.${port.name}`, {x: box.x, y: box.y + HEAD + index * PORT + PORT / 2}));
    box.instance.outputs.forEach((port, index) => ports.set(`out:${box.instance.name}.${port.name}`, {x: box.x + BOX, y: box.y + HEAD + index * PORT + PORT / 2}));
  }

  // A backward wire runs below the circuit, each on its own line.
  const below = new Map<number, number>();
  let route = top + tallest + 12;
  data.wires.forEach((wire, index) => {
    const {from, to} = wireEnds(wire, ports);
    if (!from || !to || to.x > from.x + 8) return;
    route += 12;
    below.set(index, route);
    bounds.point(from.x + 14, route).point(to.x - 14, route);
  });
  return {view: bounds.box(), boxes, inputs, outputs, ports, below};
}

/** A wire's path: a curve forward, or a route below the circuit when it runs backward. */
function wirePath(from: {x: number; y: number}, to: {x: number; y: number}, below: number): string {
  if (to.x > from.x + 8) {
    const middle = (from.x + to.x) / 2;
    return `M${from.x},${from.y} C${middle},${from.y} ${middle},${to.y} ${to.x},${to.y}`;
  }
  return `M${from.x},${from.y} h14 V${below} H${to.x - 14} V${to.y} H${to.x}`;
}

/**
 * The circuit of an example, played tick by tick through each scenario: every wire coloured by
 * the value it carries (true, false, absent, or another value), every state shown at the start
 * of the tick and after it. The data are `gatter-docs generate`'s, from the kernel's own
 * evaluation; `src` names the data file, for `gatter-docs verify-build`.
 */
export default function CircuitPlayer({data, src, title}: {data: CircuitData; src: string; title?: string}): ReactNode {
  const frames = useMemo(() => data.scenarios.flatMap((scenario, s) => scenario.ticks.map((_, t) => ({s, t}))), [data]);
  const player = usePlayer(frames.length, 1300);
  const geometry = useMemo(() => layout(data), [data]);
  const at = frames[player.frame] ?? frames[frames.length - 1];
  const scenario = data.scenarios[at.s];
  const tick = scenario.ticks[at.t];
  const value = (reference: string): string => tick.values[reference] ?? 'absent';
  const firstFrameOf = (index: number): number => frames.findIndex((frame) => frame.s === index);
  return (
    <figure
      className="gatter-animation gatter-circuit"
      data-gatter-animation="circuit"
      data-src={src}
      ref={player.ref}
      aria-label={`The circuit ${data.composite} played through its scenarios`}>
      <div className="gatter-animation__head">
        <p className="gatter-animation__title">{title ?? `${data.composite}: the circuit, tick by tick`}</p>
        <code>{data.source}</code>
      </div>
      <div className="gatter-tabs" role="group" aria-label="Scenarios">
        {data.scenarios.map((item, index) => (
          <button key={item.name} type="button" aria-pressed={index === at.s} onClick={() => player.seek(firstFrameOf(index))}>
            {item.name}
          </button>
        ))}
      </div>
      <p className="gatter-animation__caption">{scenario.summary ?? data.summary}</p>
      <div className="gatter-animation__scroll">
        <svg {...fitted(geometry.view)} role="img" aria-label={`${data.composite} at tick ${at.t} of ${scenario.name}`}>
          {data.wires.map((wire, index) => {
            const {from, to} = wireEnds(wire, geometry.ports);
            if (!from || !to) return null;
            return <path key={index} className={`gatter-wire ${valueClass(value(wire.from))}`} d={wirePath(from, to, geometry.below.get(index) ?? 0)}><title>{`${wire.from} → ${wire.to}: ${value(wire.from)}`}</title></path>;
          })}
          {geometry.inputs.map((pin) => (
            <g key={`in-${pin.name}`} className={valueClass(value(pin.name))}>
              <rect className="gatter-pin" x={pin.x} y={pin.y} width={pin.width} height={PIN_H} rx={13} />
              <text className="gatter-pin-text" x={pin.x + 10} y={pin.y + 17}>{pin.name} = <tspan className="gatter-wire-label">{value(pin.name)}</tspan></text>
            </g>
          ))}
          {geometry.outputs.map((pin) => (
            <g key={`out-${pin.name}`} className={valueClass(value(pin.name))}>
              <rect className="gatter-pin" x={pin.x} y={pin.y} width={pin.width} height={PIN_H} rx={13} />
              <text className="gatter-pin-text" x={pin.x + 10} y={pin.y + 17}>{pin.name} = <tspan className="gatter-wire-label">{value(pin.name)}</tspan></text>
            </g>
          ))}
          {geometry.boxes.map((box) => {
            const {instance} = box;
            const stateful = box.states.length > 0;
            const portsHeight = Math.max(instance.inputs.length, instance.outputs.length, 1) * PORT;
            const answer = tick.answers?.[instance.name];
            return (
              <g key={instance.name}>
                <rect className={['gatter-box', stateful && 'gatter-box--stateful', instance.role === 'oracle' && 'gatter-box--oracle'].filter(Boolean).join(' ')} x={box.x} y={box.y} width={BOX} height={box.height} rx={6} />
                <text className="gatter-box-title" x={box.x + 8} y={box.y + 18}>{instance.name}</text>
                <text className="gatter-muted" x={box.x + BOX - 8} y={box.y + 18} textAnchor="end">{instance.kind}</text>
                {instance.inputs.map((port, index) => {
                  const reference = `${instance.name}.${port.name}`;
                  const y = box.y + HEAD + index * PORT + PORT / 2;
                  return (
                    <g key={`i-${port.name}`} className={valueClass(value(reference))}>
                      <circle className="gatter-port-dot" cx={box.x} cy={y} r={4} />
                      <text className="gatter-port" x={box.x + 8} y={y + 4}>{port.name}</text>
                    </g>
                  );
                })}
                {instance.outputs.map((port, index) => {
                  const reference = `${instance.name}.${port.name}`;
                  const y = box.y + HEAD + index * PORT + PORT / 2;
                  return (
                    <g key={`o-${port.name}`} className={valueClass(value(reference))}>
                      <circle className="gatter-port-dot" cx={box.x + BOX} cy={y} r={4} />
                      <text className="gatter-port" x={box.x + BOX - 8} y={y + 4} textAnchor="end">{port.name}</text>
                      <text className="gatter-wire-label" x={box.x + BOX + 7} y={y - 5}>{value(reference)}</text>
                    </g>
                  );
                })}
                {box.states.map((state, index) => (
                  <text key={state.path} className="gatter-state" x={box.x + 8} y={box.y + HEAD + portsHeight + 14 + index * STATE_LINE}>
                    {state.label} {tick.state[state.path]} → {tick.next[state.path]}
                  </text>
                ))}
                {instance.role === 'oracle' && (
                  <text className="gatter-state" x={box.x + 8} y={box.y + HEAD + portsHeight + 14 + box.states.length * STATE_LINE}>
                    answer {answer ?? 'absent'}
                  </text>
                )}
              </g>
            );
          })}
        </svg>
      </div>
      <div className="gatter-legend" aria-hidden="true">
        <span className="gatter-v--true">true</span>
        <span className="gatter-v--false">false</span>
        <span className="gatter-v--absent">absent</span>
        <span className="gatter-v--value">another value</span>
      </div>
      <Controls player={player} label={`${scenario.name} · tick ${at.t} of ${scenario.ticks.length - 1}`} />
    </figure>
  );
}
