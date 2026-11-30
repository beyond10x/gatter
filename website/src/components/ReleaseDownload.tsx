import type {ReactNode} from 'react';
import CodeBlock from '@theme/CodeBlock';
import './gatter.css';

export interface ReleaseData {
  format: 'gatter-docs-release/1';
  source: string;
  releases: string;
  archive: string;
  sums: string;
  targets: Array<{target: string; cpu: string; libc: 'gnu' | 'musl'}>;
}

/**
 * The download section: the targets, the archive name and the checksum file, as
 * `gatter-docs generate` read them from the release workflow.
 */
export default function ReleaseDownload({data}: {data: ReleaseData}): ReactNode {
  const first = data.targets[0]?.target ?? '<target>';
  const archive = data.archive.replace('<version>', '$version').replace('<target>', '$target');
  const directory = archive.replace(/\.tar\.gz$/, '');
  const script = [
    'version=<version>',
    `target=${first}`,
    `base=${data.releases}/download/$version`,
    `curl -LO "$base/${archive}"`,
    `curl -LO "$base/${data.sums}"`,
    `sha256sum -c ${data.sums} --ignore-missing`,
    `tar -xzf "${archive}"`,
    `install -D -m 0755 "${directory}/gatter" ~/.local/bin/gatter`,
    'gatter --version',
  ].join('\n');
  return (
    <div className="gatter-download">
      <p>
        Each release carries one archive per target, <code>{data.archive}</code>, and <code>{data.sums}</code>. This
        list is read from <code>{data.source}</code>:
      </p>
      <table>
        <thead>
          <tr>
            <th>target</th>
            <th>CPU</th>
            <th>the binary</th>
          </tr>
        </thead>
        <tbody>
          {data.targets.map((target) => (
            <tr key={target.target}>
              <td><code>{target.target}</code></td>
              <td><code>{target.cpu}</code></td>
              <td>{target.libc === 'musl' ? 'static: loads no library, runs with any C library' : "loads the host's glibc"}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <CodeBlock language="console" title="download, check and install">{script}</CodeBlock>
    </div>
  );
}
