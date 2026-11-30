import type {ReactNode} from 'react';
import {Controls, count, usePlayer} from './player';
import {Delta, verdictClass} from './SearchTable';
import type {Edit, KpiColumn, Kpis, Row} from './SearchTable';
import './gatter.css';

export interface GeneticData {
  format: 'gatter-docs-genetic/1';
  source: string;
  composite: string;
  parameters: {seed: number; population: number; generations: number; crossover: number; mutation: number};
  kpis: KpiColumn[];
  evaluated: number;
  stillborn: number;
  front: Array<{delta: Edit[]; kpis: Kpis}>;
  variants: Row[];
}

const WIDTH = 560;
const HEIGHT = 320;
const PAD = 52;

/**
 * The front of `gatter search --genetic`: every variant of the search space placed by two of its
 * KPIs, appearing one by one, then the Pareto front the genetic search reached ringed. The data
 * are `gatter-docs generate`'s, held to the file's `search.genetic.expect`.
 */
export default function GeneticFront({data, src, title}: {data: GeneticData; src: string; title?: string}): ReactNode {
  const x = data.kpis.find((kpi) => kpi.better === 'lower') ?? data.kpis[0];
  const y = data.kpis.find((kpi) => kpi.better === 'higher' && kpi !== x) ?? data.kpis.find((kpi) => kpi !== x) ?? x;
  const placed = data.variants.filter((row) => row.kpis);
  const player = usePlayer(placed.length + 2, 800);
  const frame = player.frame;
  const front = new Set(data.front.map((member) => JSON.stringify(member.delta)));
  const values = (kpi: KpiColumn) => placed.map((row) => row.kpis![kpi.name]).concat([kpi.min, kpi.max].filter((bound): bound is number => bound !== undefined));
  const range = (kpi: KpiColumn): [number, number] => {
    const all = values(kpi);
    const low = Math.min(...all);
    const high = Math.max(...all);
    const pad = (high - low || 1) * 0.15;
    return [low - pad, high + pad];
  };
  const [x0, x1] = range(x);
  const [y0, y1] = range(y);
  const sx = (value: number): number => PAD + ((value - x0) / (x1 - x0)) * (WIDTH - PAD * 1.5);
  const sy = (value: number): number => HEIGHT - PAD - ((value - y0) / (y1 - y0)) * (HEIGHT - PAD * 1.5);
  const ringed = frame >= placed.length + 1;
  const bound = (kpi: KpiColumn, axis: 'x' | 'y') => [kpi.min, kpi.max].filter((value): value is number => value !== undefined).map((value) => axis === 'x'
    ? <line key={`x${value}`} className="gatter-bound" x1={sx(value)} x2={sx(value)} y1={PAD / 2} y2={HEIGHT - PAD} />
    : <line key={`y${value}`} className="gatter-bound" x1={PAD} x2={WIDTH - PAD / 2} y1={sy(value)} y2={sy(value)} />);
  return (
    <figure className="gatter-animation gatter-front" data-gatter-animation="genetic" data-src={src} ref={player.ref} aria-label={`The genetic search over ${data.composite}`}>
      <div className="gatter-animation__head">
        <p className="gatter-animation__title">{title ?? `${data.composite}: the front of the genetic search`}</p>
        <code>{data.source}</code>
      </div>
      <p className="gatter-animation__caption">
        Seed {data.parameters.seed}, population {data.parameters.population}, {count(data.parameters.generations, 'generation')}, crossover {data.parameters.crossover} %, mutation {data.parameters.mutation} %: {count(data.evaluated, 'variant')} evaluated, {data.stillborn} stillborn. Each dot is a variant that is not stillborn, placed by <code>{x.name}</code> ({x.unit}, {x.better ?? 'no direction'} is better) and <code>{y.name}</code> ({y.unit}, {y.better ?? 'no direction'} is better); a dashed line is a bound.
      </p>
      <div className="gatter-animation__scroll">
        <svg width={WIDTH} height={HEIGHT} viewBox={`0 0 ${WIDTH} ${HEIGHT}`} role="img" aria-label={`${x.name} against ${y.name}`}>
          <line className="gatter-axis" x1={PAD} x2={WIDTH - PAD / 2} y1={HEIGHT - PAD} y2={HEIGHT - PAD} />
          <line className="gatter-axis" x1={PAD} x2={PAD} y1={PAD / 2} y2={HEIGHT - PAD} />
          <text className="gatter-muted" x={WIDTH - PAD / 2} y={HEIGHT - PAD + 30} textAnchor="end">{x.name} ({x.unit})</text>
          <text className="gatter-muted" x={PAD - 8} y={PAD / 2 - 8}>{y.name} ({y.unit})</text>
          <text className="gatter-muted" x={PAD} y={HEIGHT - PAD + 16} textAnchor="middle">{+x0.toFixed(3)}</text>
          <text className="gatter-muted" x={WIDTH - PAD / 2} y={HEIGHT - PAD + 16} textAnchor="middle">{+x1.toFixed(3)}</text>
          <text className="gatter-muted" x={PAD - 6} y={HEIGHT - PAD} textAnchor="end">{+y0.toFixed(3)}</text>
          <text className="gatter-muted" x={PAD - 6} y={PAD / 2 + 10} textAnchor="end">{+y1.toFixed(3)}</text>
          {bound(x, 'x')}
          {bound(y, 'y')}
          {placed.map((row, index) => {
            const kpis = row.kpis!;
            const cx = sx(kpis[x.name]);
            const cy = sy(kpis[y.name]);
            const onFront = front.has(JSON.stringify(row.delta));
            return (
              <g key={index} className={`${verdictClass(row.verdict)} ${index < frame ? '' : 'gatter-hidden'}`}>
                <circle className="gatter-point" cx={cx} cy={cy} r={6}>
                  <title>{`${row.delta.map((edit) => `${edit.point}=${edit.value}`).join(', ') || 'the base circuit'}: ${row.verdict}`}</title>
                </circle>
                {ringed && onFront && <circle className="gatter-point--front" cx={cx} cy={cy} r={11} />}
              </g>
            );
          })}
        </svg>
      </div>
      <div className="gatter-legend" aria-hidden="true">
        <span className="gatter-v--true">passes</span>
        <span className="gatter-v--false">fails or out of bounds</span>
        <span className="gatter-v--value">ringed: on the front</span>
      </div>
      {ringed && (
        <table>
          <thead>
            <tr>
              <th>front member</th>
              {data.kpis.map((kpi) => <th key={kpi.name}>{kpi.name}</th>)}
            </tr>
          </thead>
          <tbody>
            {data.front.map((member, index) => (
              <tr key={index}>
                <td><Delta delta={member.delta} /></td>
                {data.kpis.map((kpi) => <td key={kpi.name}>{member.kpis[kpi.name] ?? '–'}</td>)}
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <Controls player={player} label={ringed ? `the front: ${count(data.front.length, 'variant')}` : `${Math.min(frame, placed.length)} of ${count(placed.length, 'variant')} placed`} />
    </figure>
  );
}
