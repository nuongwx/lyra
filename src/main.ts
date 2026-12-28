import { mount } from 'svelte';

import App from './App.svelte';
import './app.css';
import Customize from './Customize.svelte';
import Preview from './Preview.svelte';
import Widget from './Widget.svelte';

const target = document.getElementById('app');
if (!target) throw new Error('index.html has no #app element');

const views = { lyrics: App, widget: Widget, customize: Customize, preview: Preview };
const wanted = new URLSearchParams(location.search).get('view') ?? '';
const view = Object.hasOwn(views, wanted) ? (wanted as keyof typeof views) : 'lyrics';
document.documentElement.classList.toggle('widget', view === 'widget');

export default mount(views[view], { target });
