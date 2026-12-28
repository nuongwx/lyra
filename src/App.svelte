<script lang="ts">
  import Message from './lib/Message.svelte';
  import NowPlaying from './lib/NowPlaying.svelte';
  import PlainLyrics from './lib/PlainLyrics.svelte';
  import { Session } from './lib/session.svelte';
  import SyncedLyrics from './lib/SyncedLyrics.svelte';

  const session = new Session();
  const lyrics = $derived(session.lyrics);
</script>

<div class="window">
  <main>
    {#if session.failure}
      <Message title="lyra lost its connection" detail={session.failure} />
    {:else if lyrics.state === 'idle'}
      <Message
        title="Nothing playing"
        detail="Play a song in Spotify and its lyrics show up here."
      />
    {:else if lyrics.state === 'searching'}
      <Message title="Looking for lyrics" />
    {:else if lyrics.state === 'notFound'}
      <Message
        title="No lyrics for this one"
        detail="Have them yourself? Save them as “Artist - Title.lrc” in the lyrics folder."
      />
    {:else if lyrics.state === 'error'}
      <Message
        title="Couldn’t reach the lyrics service"
        detail="Trying again in a few seconds. {lyrics.message}"
      />
    {:else if lyrics.lyrics.instrumental}
      <Message title="Instrumental" detail="No words in this one. Enjoy." />
    {:else if lyrics.lyrics.synced}
      {#key lyrics.lyrics}
        <SyncedLyrics lines={lyrics.lyrics.lines} positionMs={session.lyricsMs} />
      {/key}
    {:else}
      {#key lyrics.lyrics}
        <PlainLyrics lines={lyrics.lyrics.lines} />
      {/key}
    {/if}
  </main>
  {#if session.playback}
    <NowPlaying
      playback={session.playback}
      positionMs={session.positionMs}
      synced={lyrics.state === 'found' && lyrics.lyrics.synced}
    />
  {/if}
</div>

<style>
  .window {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  main {
    flex: 1;
    min-height: 0;
  }
</style>
