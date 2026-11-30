import type {ReactNode} from 'react';
import CodeBlock from '@theme/CodeBlock';

export interface SourceData {
  format: 'gatter-docs-source/1';
  file: string;
  composite: string;
  summary: string;
  text: string;
}

/** The example file as committed, collapsed by default. */
export default function ExampleSource({data}: {data: SourceData}): ReactNode {
  return (
    <details>
      <summary>
        The file <code>{data.file}</code>
      </summary>
      <CodeBlock language="yaml" title={data.file} showLineNumbers>
        {data.text}
      </CodeBlock>
    </details>
  );
}
