import type {ReactNode} from 'react';
import {Controls, count, usePlayer} from './player';
import './gatter.css';

export interface Edit {
  point: string;
  value: string;
}

export type Kpis = Record<string, number>;

export interface Row {
  delta: Edit[];
  verdict: 'passes' | 'fails-scenarios' | 'fails-property' | 'out-of-bounds' | 'stillborn';
  refusal?: {command: string; word: string; at: string};
  scenario?: {name: string; tick: number; port: string; expected: unknown; actual: unknown};
  property?: {name: string; trace: Array<Record<string, unknown>>};
  kpis?: Kpis;
  broken?: string;
}

export interface KpiColumn {
  name: string;
  unit: string;
  better?: 'lower' | 'higher';
  min?: number;
  max?: number;
}

export interface SearchData {
  format: 'gatter-docs-search/1';
  source: string;
  composite: string;
  mode: string;
  require: string[];
  points: Array<{name: string; point: string; at: string; values: string[]}>;
  kpis: KpiColumn[];
  product: number;
  rows: Row[];
  front?: Array<{delta: Edit[]; kpis: Kpis}>;
}

export function verdictClass(verdict: Row['verdict']): string {
  return verdict === 'passes' ? 'gatter-v--true' : verdict === 'stillborn' ? 'gatter-v--absent' : 'gatter-v--false';
}

export function Delta({delta}: {delta: Edit[]}): ReactNode {
  if (delta.length === 0) return <span className="gatter-delta">the base circuit</span>;
  return <span className="gatter-delta">{delta.map((edit) => `${edit.point} = ${edit.value}`).join(', ')}</span>;
}

function plain(value: unknown): string {
  return typeof value === 'string' ? value : JSON.stringify(value);
}

function Detail({row}: {row: Row}): ReactNode {
  if (row.refusal) return <>check refuses it: <code>{row.refusal.word}</code> at <code>{row.refusal.at}</code></>;
  if (row.scenario) {
    const {name, tick, port, expected, actual} = row.scenario;
    return <>scenario <code>{name}</code>, tick {tick}: <code>{port}</code> is <code>{plain(actual)}</code>, expected <code>{plain(expected)}</code></>;
  }
  if (row.property) {
    const steps = row.property.trace.map((tick) => Object.entries(tick).map(([key, value]) => `${key}=${plain(value)}`).join(' '));
    return <>property <code>{row.property.name}</code> fails after {count(steps.length, 'tick')}: <code>{steps.join(' → ')}</code></>;
  }
  if (row.broken) return <>outside the bounds of <code>{row.broken}</code></>;
  return <>every scenario and every required property</>;
}

/**
 * The exhaustive search of an example: one row per variant, appearing in enumeration order with
 * its verdict, the refusal of a stillborn variant, the first failing tick, the failing
 * property's trace, and the KPIs when the composite declares them. The data are
 * `gatter-docs generate`'s, from `gatter-variant`, held to the file's `search.expect`.
 */
export default function SearchTable({data, src, title}: {data: SearchData; src: string; title?: string}): ReactNode {
  const player = usePlayer(data.rows.length + 1, 900);
  const shown = player.frame;
  const front = new Set((data.front ?? []).map((member) => JSON.stringify(member.delta)));
  return (
    <figure className="gatter-animation gatter-search" data-gatter-animation="search" data-src={src} ref={player.ref} aria-label={`The search over ${data.composite}`}>
      <div className="gatter-animation__head">
        <p className="gatter-animation__title">{title ?? `${data.composite}: ${count(data.product, 'variant')}, evaluated`}</p>
        <code>{data.source}</code>
      </div>
      <p className="gatter-animation__caption">
        Mutation points:{' '}
        {data.points.map((point, index) => (
          <span key={point.name}>
            {index > 0 && '; '}
            <code>{point.name}</code> ({point.point} at <code>{point.at}</code>: {point.values.join(', ')})
          </span>
        ))}
        . {data.require.length ? <>Required properties: {data.require.map((name) => <code key={name}>{name}</code>)}.</> : 'No property is required.'}
      </p>
      <div className="gatter-animation__scroll">
        <table>
          <thead>
            <tr>
              <th>#</th>
              <th>delta</th>
              <th>verdict</th>
              <th>why</th>
              {data.kpis.map((kpi) => <th key={kpi.name}>{kpi.name}</th>)}
            </tr>
          </thead>
          <tbody>
            {data.rows.map((row, index) => (
              <tr key={index} className={index >= shown ? 'gatter-row--pending' : index === shown - 1 && player.playing ? 'gatter-row--new' : undefined}>
                <td>{index}</td>
                <td><Delta delta={row.delta} />{front.has(JSON.stringify(row.delta)) && <> <span className="gatter-chip gatter-v--value">front</span></>}</td>
                <td><span className={`gatter-chip ${verdictClass(row.verdict)}`}>{row.verdict}</span></td>
                <td><Detail row={row} /></td>
                {data.kpis.map((kpi) => <td key={kpi.name}>{row.kpis?.[kpi.name] ?? '–'}</td>)}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <Controls player={player} label={`${shown} of ${count(data.rows.length, 'variant')}`} />
    </figure>
  );
}
