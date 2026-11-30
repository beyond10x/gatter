import type {SidebarsConfig} from '@docusaurus/plugin-content-docs';

const sidebars: SidebarsConfig = {
  docsSidebar: [
    {
      type: 'category',
      label: 'Start here',
      collapsed: false,
      items: ['index', 'getting-started'],
    },
    {
      type: 'category',
      label: 'Guides',
      collapsed: false,
      items: ['concepts', 'commands'],
    },
    {
      type: 'category',
      label: 'Examples',
      collapsed: false,
      link: {type: 'doc', id: 'examples/index'},
      items: [
        'examples/confirm',
        'examples/nested',
        'examples/behaviour-tree',
        'examples/llm-route',
        'examples/kpi',
        'examples/learned',
        'examples/kind-point-entry',
        'examples/kind-point-params',
        'examples/flatten-at-limit',
      ],
    },
  ],
};

export default sidebars;
