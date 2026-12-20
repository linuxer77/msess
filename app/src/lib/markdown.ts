// Escape once, before emitting any markup. No raw tags, attributes from input,
// or clickable links. Code spans bypass all other inline substitutions.
function escape(text: string) {
  return text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;').replaceAll("'", '&#39;');
}
function inline(text: string) {
  return text.split(/(`[^`\n]+`)/g).map((chunk, i) => i % 2 ?
    '<code>' + chunk.slice(1, -1) + '</code>' :
    chunk.replace(/\*\*([^*\n]+)\*\*/g, '<strong>$1</strong>')
      .replace(/\*([^*\n]+)\*/g, '<em>$1</em>')
      .replace(/(^|\s)_([^_\n]+)_(?=\s|$)/g, '$1<em>$2</em>')
  ).join('');
}
export function markdown(text: string) {
  const html: string[] = [];
  let mode = '', code = false;
  function close() {
    if (mode) html.push('</' + mode + '>');
    mode = '';
  }
  for (const line of escape(text).split(/\r?\n/)) {
    if (/^\s*```/.test(line)) {
      close();
      html.push(code ? '</code></pre>' : '<pre><code>');
      code = !code;
    } else if (code) html.push(line + '\n');
    else if (!line.trim()) close();
    else if (/^#{1,6} /.test(line)) {
      close(); html.push('<h3>' + inline(line.replace(/^#+ /, '')) + '</h3>');
    } else {
      const list = line.match(/^\s*([-*+]|\d+\.)\s+(.+)/);
      const next = list ? list[1].endsWith('.') ? 'ol' : 'ul' : 'p';
      if (mode !== next) { close(); mode = next; html.push('<' + mode + '>'); }
      else if (!list) html.push(' ');
      html.push(list ? '<li>' + inline(list[2]) + '</li>' : inline(line));
    }
  }
  close();
  if (code) html.push('</code></pre>');
  return html.join('');
}
