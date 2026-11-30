import type {Config, Plugin} from '@docusaurus/types';
import type * as Preset from '@docusaurus/preset-classic';
import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {withProductSite} from '@beyond10x/docs-system/product-site';

// The pages are website/docs/. The landing page is src/pages/index.tsx, which draws product.json
// with the docs-system product template. Every file under data/ is written by
// `gatter-docs generate` from real runs; the build copies data/ to build/data/, where each
// animation's data-src names its file, so `gatter-docs verify-build` can compare the two.

const siteDir = path.dirname(fileURLToPath(import.meta.url));

/** Copies data/ into the build, under the same name. */
function generatedData(): Plugin {
  return {
    name: 'gatter-generated-data',
    async postBuild({outDir}) {
      fs.cpSync(path.join(siteDir, 'data'), path.join(outDir, 'data'), {recursive: true});
    },
  };
}

const config: Config = {
  title: 'gatter',
  tagline: 'Describe behaviour as a circuit, then check it, run it, explore it and search its variants.',

  future: {v4: true},
  url: 'https://beyond10x.github.io',
  baseUrl: '/gatter/',
  organizationName: 'beyond10x',
  projectName: 'gatter',
  deploymentBranch: 'gh-pages',
  trailingSlash: false,
  onBrokenLinks: 'throw',
  onBrokenAnchors: 'throw',

  markdown: {
    hooks: {onBrokenMarkdownLinks: 'throw'},
  },
  i18n: {defaultLocale: 'en', locales: ['en']},

  presets: [
    [
      'classic',
      {
        docs: {
          path: 'docs',
          sidebarPath: './sidebars.ts',
          routeBasePath: 'docs',
          editUrl: 'https://github.com/beyond10x/gatter/tree/main/website/',
        },
        blog: false,
      } satisfies Preset.Options,
    ],
  ],

  plugins: [generatedData],

  themeConfig: {
    navbar: {
      title: 'gatter',
      items: [
        {to: '/docs/getting-started', label: 'Get started', position: 'left'},
        {to: '/docs/concepts', label: 'Concepts', position: 'left'},
        {to: '/docs/commands', label: 'Commands', position: 'left'},
        {to: '/docs/examples', label: 'Examples', position: 'left', activeBaseRegex: '^/gatter/docs/examples'},
        {href: 'https://github.com/beyond10x/gatter', label: 'GitHub', position: 'right'},
      ],
    },
    footer: {
      links: [
        {
          title: 'Documentation',
          items: [
            {label: 'Get started', to: '/docs/getting-started'},
            {label: 'Concepts', to: '/docs/concepts'},
            {label: 'Commands', to: '/docs/commands'},
            {label: 'Examples', to: '/docs/examples'},
          ],
        },
        {
          title: 'Project',
          items: [
            {label: 'Source', href: 'https://github.com/beyond10x/gatter'},
            {label: 'Design', href: 'https://github.com/beyond10x/gatter/blob/main/docs/design/gatter-v0.1.md'},
            {label: 'Releases', href: 'https://github.com/beyond10x/gatter/releases'},
          ],
        },
      ],
      copyright: 'A beyond10x project · Apache-2.0 · built with Docusaurus and the docs-system product template.',
    },
  } satisfies Preset.ThemeConfig,
};

const site = withProductSite(config, {mark: 'G'});

// withProductSite adds its static directories as absolute paths, which the build would ship in its
// bundle; they are made relative to the site so no machine path reaches the built site.
export default {
  ...site,
  staticDirectories: site.staticDirectories?.map((directory) =>
    directory && path.isAbsolute(directory) ? path.relative(siteDir, directory) : directory,
  ),
} satisfies Config;
