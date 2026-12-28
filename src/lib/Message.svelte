<script lang="ts">
  let { title, detail = '' }: { title: string; detail?: string } = $props();
</script>

<div class="message" role="status">
  <p class="title">{title}</p>
  {#if detail}<p class="detail">{detail}</p>{/if}
</div>

<style>
  .message {
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 0.6rem;
    height: 100%;
    padding: 1.5rem;
    overflow-wrap: anywhere;
  }

  .title {
    font-size: var(--lyric-size);
    font-weight: 650;
    line-height: 1.2;
    text-wrap: balance;
  }

  .detail {
    max-width: 38ch;
    line-height: 1.5;
    color: var(--muted);
  }
</style>
