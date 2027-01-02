import starlight from '@astrojs/starlight';
import {defineConfig} from 'astro/config';

export default defineConfig({
  site: 'https://thinpane.dev',
  // The logos are outside of this folder.
  vite: {server: {fs: {allow: ['..']}}},
  integrations: [
    starlight({
      title: 'Thinpane',
      description: 'React Native for desktop apps, without a browser inside.',
      logo: {
        light: '../assets/logo/name-light.svg',
        dark: '../assets/logo/name-dark.svg',
        replacesTitle: true,
      },
      favicon: '/favicon.png',
      social: [{icon: 'github', label: 'GitHub', href: 'https://github.com/thinpane/thinpane'}],
      editLink: {baseUrl: 'https://github.com/thinpane/thinpane/edit/main/website/'},
      customCss: ['@fontsource-variable/geist', './src/docs.css'],
      sidebar: [
        'docs',
        'docs/app',
        'docs/windows',
        'docs/keyboard-and-mouse',
        'docs/native-code',
        'docs/clipboard',
        'docs/files',
        'docs/databases',
        'docs/notifications',
        'docs/secrets',
        'docs/svg',
        'docs/terminals',
        'docs/testing',
        'docs/packaging',
        'docs/api',
        'docs/differences',
      ],
    }),
  ],
});
