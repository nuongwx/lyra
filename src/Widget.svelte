<script lang="ts">
  import { act } from './lib/backend';
  import type { Action } from './lib/layout/actions';
  import { Look, message } from './lib/look.svelte';
  import { Session } from './lib/session.svelte';
  import Strip from './lib/Strip.svelte';

  const MESSAGE_MS = 8_000;
  const LIT_UP_MS = 1_500;

  const session = new Session();
  const look = new Look(() => session.preferences);
  let hover = $state(false);

  const problem = $derived(session.failure || session.preferences.problem || look.problem);
  let notice = $state('');
  let noticeTimer: ReturnType<typeof setTimeout> | undefined;

  function notify(text: string) {
    notice = text;
    clearTimeout(noticeTimer);
    noticeTimer = setTimeout(() => (notice = ''), MESSAGE_MS);
  }

  $effect(() => {
    notify(problem);
  });

  let found = $state(false);
  $effect(() => {
    if (session.calls === 0) return;
    found = true;
    const timer = setTimeout(() => (found = false), LIT_UP_MS);
    return () => {
      clearTimeout(timer);
    };
  });

  function run(action: Action) {
    act(action).catch((error: unknown) => {
      notify(message(error));
    });
  }
</script>

<svelte:body
  oncontextmenu={(event: MouseEvent) => {
    event.preventDefault();
    run('menu');
  }}
  onpointerenter={() => (hover = true)}
  onpointerleave={() => (hover = false)}
/>

<Strip
  {look}
  light={session.preferences.lightTaskbar}
  playback={session.playback}
  lyrics={session.lyrics}
  positionMs={session.positionMs}
  lyricsMs={session.lyricsMs}
  cover={session.cover}
  {hover}
  lit={found}
  message={notice || (session.playback ? '' : problem)}
  {run}
>
  {#if problem}
    <button
      class="badge"
      aria-label={problem}
      onclick={(event) => {
        event.stopPropagation();
        notify(problem);
      }}
    >
      !
    </button>
  {/if}
</Strip>

<style>
  .badge {
    flex: none;
    width: 18px;
    height: 18px;
    margin-left: 8px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    font-weight: 700;
    font-size: 12px;
    color: #000;
    background: #ffb900;
  }
</style>
