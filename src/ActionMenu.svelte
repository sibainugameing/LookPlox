<script lang="ts">
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  let { target, onopen, onclose, ondone }: {
    target: { name: string; path: string };
    onopen: () => void;
    onclose: () => void;
    ondone: () => void;
  } = $props();

  type App = { name: string; path: string; is_default: boolean };
  type Info = { size: number | null; created: number | null; modified: number | null; is_dir: boolean };
  type Item = { label: string; run: () => unknown };

  let page = $state<"main" | "apps" | "info">("main");
  let apps = $state<App[]>([]);
  let info = $state<Info | null>(null);
  let selected = $state(0);
  let message = $state("");
  let list: HTMLElement;

  function show(next: typeof page) {
    page = next;
    selected = 0;
    message = "";
  }

  async function attempt(task: () => Promise<unknown>) {
    try {
      await task();
    } catch (error) {
      message = String(error);
    }
  }

  const items = $derived.by((): Item[] => {
    if (page === "apps") {
      return apps.map((app) => ({
        label: app.name + (app.is_default ? "（デフォルト）" : ""),
        run: () => attempt(async () => {
          await invoke("open_with", { path: target.path, app: app.path });
          ondone();
        }),
      }));
    }
    if (page === "info") return [];
    return [
      { label: "開く", run: onopen },
      { label: "このアプリケーションで開く ›", run: () => attempt(async () => {
        apps = [];
        show("apps");
        message = "読み込み中…";
        apps = await invoke<App[]>("list_open_with", { path: target.path });
        message = apps.length ? "" : "開けるアプリが見つかりません";
      }) },
      { label: "情報を見る", run: () => attempt(async () => {
        info = await invoke<Info>("get_file_info", { path: target.path });
        show("info");
      }) },
      { label: "Finderで表示", run: () => attempt(async () => {
        await invoke("reveal_path", { path: target.path });
        ondone();
      }) },
      { label: "パスをコピー", run: () => attempt(async () => {
        await navigator.clipboard.writeText(target.path);
        message = "コピーしました";
      }) },
    ];
  });

  const date = (value: number | null) => (value ? new Date(value).toLocaleString("ja-JP") : "—");
  const size = (value: number | null) => {
    if (value === null) return "—";
    if (value < 1000) return value + " バイト";
    const unit = Math.min(Math.floor(Math.log10(value) / 3), 4);
    return (value / 1000 ** unit).toFixed(1) + " " + ["", "KB", "MB", "GB", "TB"][unit];
  };

  const back = () => (page === "main" ? onclose() : show("main"));

  async function keydown(event: KeyboardEvent) {
    if (event.key === "Escape" || event.key === "ArrowLeft") back();
    else if (event.key === "ArrowDown") selected = Math.max(0, Math.min(selected + 1, items.length - 1));
    else if (event.key === "ArrowUp") selected = Math.max(selected - 1, 0);
    else if ((event.key === "Enter" || event.key === "ArrowRight") && !event.repeat) items[selected]?.run();
    else return;
    event.preventDefault();
    await tick();
    list?.querySelector(".on")?.scrollIntoView({ block: "nearest" });
  }

  onMount(() => (document.activeElement as HTMLElement | null)?.blur());
</script>

<svelte:window onkeydown={keydown} />

<section class="menu" bind:this={list} aria-label="アクション">
  <header><button type="button" onclick={back}>‹</button><strong>{target.name}</strong></header>
  {#if page === "info" && info}
    <dl>
      <dt>種類</dt><dd>{info.is_dir ? "フォルダ" : (target.path.match(/\.([^./]+)$/)?.[1].toUpperCase() ?? "ファイル")}</dd>
      <dt>サイズ</dt><dd>{size(info.size)}</dd>
      <dt>作成日</dt><dd>{date(info.created)}</dd>
      <dt>変更日</dt><dd>{date(info.modified)}</dd>
      <dt>場所</dt><dd>{target.path}</dd>
    </dl>
  {/if}
  {#each items as item, index}
    <button type="button" class="item" class:on={index === selected}
      onmouseenter={() => (selected = index)} onclick={item.run}>{item.label}</button>
  {/each}
  {#if message}<p>{message}</p>{/if}
</section>

<style>
  .menu { margin-top: 10px; max-height: 320px; overflow-y: auto; padding: 8px; border-radius: 16px;
    background: Canvas; color: CanvasText; font-size: 14px; }
  header { display: flex; gap: 8px; padding: 4px 8px 8px; overflow-wrap: anywhere; }
  button { border: 0; background: none; color: inherit; font: inherit; cursor: pointer; }
  .item { display: block; width: 100%; text-align: left; padding: 8px 12px; border-radius: 8px; }
  .item.on { background: color-mix(in srgb, CanvasText 12%, transparent); }
  dl { display: grid; grid-template-columns: 72px 1fr; gap: 8px; margin: 8px 12px; }
  dt { opacity: .6; }
  dd { margin: 0; overflow-wrap: anywhere; user-select: text; }
  p { margin: 8px 12px; opacity: .7; }
</style>
