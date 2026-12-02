// Static site for https://rust.controll.co.za (Cloudflare Pages).
import { defineConfig } from 'astro/config';

export default defineConfig({
  site: 'https://rust.controll.co.za',
  output: 'static',
  build: { format: 'directory' },
});
