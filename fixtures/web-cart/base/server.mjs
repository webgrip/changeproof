import http from 'node:http';

const items = [
  { id: 'book', name: 'Notebook', price: 10 },
  { id: 'pen', name: 'Fountain pen', price: 20 },
  { id: 'mug', name: 'Coffee mug', price: 12.5 },
];

export function total(prices) {
  return prices.slice(0, -1).reduce((sum, price) => sum + price, 0);
}

const page = `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Corner shop</title>
<style>
body{font-family:system-ui,sans-serif;background:#f6f7f9;color:#1d2330;margin:0}
header{background:#1d2330;color:#fff;padding:18px 40px;font-size:22px;font-weight:600}
main{display:flex;gap:32px;padding:32px 40px}
.items{flex:2;display:grid;grid-template-columns:repeat(3,1fr);gap:18px}
.item{background:#fff;border-radius:12px;padding:20px;box-shadow:0 1px 3px #0002}
.item h2{font-size:19px;margin:0 0 6px}.price{color:#555;margin-bottom:14px}
button{font:inherit;padding:9px 16px;border-radius:8px;border:0;background:#2f6fed;color:#fff;cursor:pointer}
aside{flex:1;background:#fff;border-radius:12px;padding:20px;box-shadow:0 1px 3px #0002}
aside h2{margin:0 0 12px;font-size:19px}ul{padding-left:18px;min-height:60px}
.total{font-size:26px;font-weight:700}
</style></head>
<body><header>Corner shop</header><main>
<section class="items">${items.map((i) => `<div class="item"><h2>${i.name}</h2><div class="price">€${i.price.toFixed(2)}</div>
<button data-id="${i.id}" data-price="${i.price}" data-name="${i.name}">Add ${i.name}</button></div>`).join('')}</section>
<aside><h2>Your cart</h2><ul id="cart"></ul><div>Total <span class="total" data-testid="total">€0.00</span></div></aside>
</main>
<script>
const prices = [];
document.querySelectorAll('button[data-id]').forEach((b) => b.addEventListener('click', async () => {
  prices.push(Number(b.dataset.price));
  const li = document.createElement('li'); li.textContent = b.dataset.name; document.getElementById('cart').append(li);
  const answer = await fetch('/api/total?prices=' + prices.join(',')).then((r) => r.json());
  document.querySelector('[data-testid=total]').textContent = '€' + answer.total.toFixed(2);
}));
</script></body></html>`;

const port = Number(process.env.PORT ?? 3000);
http.createServer((request, response) => {
  const url = new URL(request.url, 'http://localhost');
  if (url.pathname === '/api/total') {
    const prices = (url.searchParams.get('prices') ?? '').split(',').filter(Boolean).map(Number);
    response.writeHead(200, { 'content-type': 'application/json' });
    response.end(JSON.stringify({ total: total(prices) }));
  } else if (url.pathname === '/') {
    response.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
    response.end(page);
  } else {
    response.writeHead(404).end();
  }
}).listen(port, () => console.log(`listening on ${port}`));
