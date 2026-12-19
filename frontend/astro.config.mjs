// @ts-check
import { defineConfig } from 'astro/config'
import sitemap from '@astrojs/sitemap'

// https://astro.build/config
export default defineConfig({
  site: 'https://fundacionseno.org',
  output: 'static',

  build: {
    inlineStylesheets: 'always'
  },

  experimental: {
    csp: {
      directives: [
        "default-src 'self'",

        "img-src 'self' data: blob: https://pub-508ef05ca2d548c1b336a8b1f0f31c83.r2.dev https://media.fundacionseno.org https://pub-e64d42a022df404ab667f9307dd13463.r2.dev",

        "font-src 'self' data:",

        "connect-src 'self' https://sitio-web-fundacion-seno.fly.dev https://api.fundacionseno.org https://sitio-web-testing.fly.dev",

        "frame-src 'self' https://www.google.com https://maps.google.com"
      ]
    }
  },

  integrations: [
    sitemap({
      filter: (page) => {
        const pathname = new URL(page).pathname

        return (
          !pathname.startsWith('/plataforma') &&
          !pathname.startsWith('/login') &&
          pathname !== '/404' &&
          pathname !== '/404/'
        )
      }
    })
  ]
})
