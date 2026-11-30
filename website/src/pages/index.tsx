import type {ComponentType, ReactNode} from 'react';
import Link from '@docusaurus/Link';
import ThemeLayout from '@theme/Layout';
import {ProductLanding} from '@beyond10x/docs-system/product';
import {landingDescription, landingTitle} from '@beyond10x/docs-system/product-data';
import type {ProductLandingData, StatusDocument, TerminalSession} from '@beyond10x/docs-system/product-data';
import landingJson from '@site/product.json';
import hero from '@site/data/landing/hero.json';
import status from '@site/data/status.json';
import circuit from '@site/data/examples/confirm/circuit.json';
import explore from '@site/data/examples/confirm/explore.json';
import search from '@site/data/examples/confirm/search.json';
import CircuitPlayer, {type CircuitData} from '@site/src/components/CircuitPlayer';
import ExploreGraph, {type ExploreData} from '@site/src/components/ExploreGraph';
import SearchTable, {type SearchData} from '@site/src/components/SearchTable';

const Layout = ThemeLayout as unknown as ComponentType<{title?: string; description?: string; wrapperClassName?: string; children?: ReactNode}>;

/**
 * product.json names its generated files by path (`data/landing/hero.json`, `data/status.json`);
 * they are imported here and put in place, because withProductSite's `landing` option would
 * register the data under its absolute path on the build machine and ship that path.
 */
function landing(): ProductLandingData {
  const data = structuredClone(landingJson) as unknown as ProductLandingData;
  if (data.product.art?.kind === 'terminal') data.product.art.session = hero as unknown as TerminalSession;
  for (const section of data.sections) {
    if (section.kind === 'status') {
      const document = status as unknown as StatusDocument;
      section.items = document.items;
      section.source = document.source;
    }
  }
  return data;
}

const data = landing();

export default function Home(): ReactNode {
  return (
    <Layout title={landingTitle(data.product, 'gatter')} description={landingDescription(data.product)} wrapperClassName="b10x-product-page">
      <main id="b10x-product-main">
        <ProductLanding data={data} />
        <section className="gatter-live" aria-labelledby="gatter-live-title">
          <h2 id="gatter-live-title">The confirm example, running</h2>
          <p>
            A request confirmed by an acknowledgement on a later tick: a register, a gate, a negation and a state
            machine. Each view below is drawn from the kernel's own run over{' '}
            <Link to="/docs/examples/confirm">
              <code>spec/examples/confirm.yaml</code>
            </Link>
            , recorded when the site was generated.
          </p>
          <CircuitPlayer data={circuit as unknown as CircuitData} src="data/examples/confirm/circuit.json" />
          <ExploreGraph data={explore as unknown as ExploreData} src="data/examples/confirm/explore.json" />
          <SearchTable data={search as unknown as SearchData} src="data/examples/confirm/search.json" />
        </section>
      </main>
    </Layout>
  );
}
