// @ts-check
import { defineConfig } from 'astro/config'
import sitemap from '@astrojs/sitemap'

const DEFAULT_TESTING_API_URL = 'https://testing.api.fundacionseno.org'
const DEFAULT_TESTING_IMG_URL = 'https://testing.media.fundacionseno.org'
const PRODUCTION_HOSTS = new Set([
  'sitio-web-fundacion-seno.fly.dev',
  'api.fundacionseno.org',
  'media.fundacionseno.org',
  'pub-508ef05ca2d548c1b336a8b1f0f31c83.r2.dev',
])

function assertNotProductionUrl(name, rawUrl) {
  if (!rawUrl) return
  let host
  try {
    host = new URL(rawUrl).hostname.toLowerCase()
  } catch {
    throw new Error(`astro.testing.config.mjs: ${name} no es una URL válida (${rawUrl})`)
  }
  if (PRODUCTION_HOSTS.has(host)) {
    throw new Error(
      `astro.testing.config.mjs: ${name} apunta a producción (${host}). ` +
        `Usá ${DEFAULT_TESTING_API_URL} / ${DEFAULT_TESTING_IMG_URL}.`
    )
  }
}

if (process.argv.includes('build')) {
  assertNotProductionUrl('PUBLIC_API_URL', process.env.PUBLIC_API_URL)
  assertNotProductionUrl('PUBLIC_IMG_URL', process.env.PUBLIC_IMG_URL)
  if (!process.env.PUBLIC_API_URL) {
    process.env.PUBLIC_API_URL = DEFAULT_TESTING_API_URL
  }
  if (!process.env.PUBLIC_IMG_URL) {
    process.env.PUBLIC_IMG_URL = DEFAULT_TESTING_IMG_URL
  }
}

export default defineConfig({
  site:
    process.env.TESTING_SITE_URL ||
    'https://sitio-web-testing.sieghartsantiago.workers.dev',

  output: 'static',

  build: {
    inlineStylesheets: 'always',
  },

  experimental: {
    csp: {
      scriptDirective: {
        hashes: ['sha256-4LQTWpwPiC/D5swR0+zGj3hzErCBaJTOqmui5SDvh2Q='],
      },
      directives: [
        "default-src 'self'",
        "img-src 'self' data: blob: https://pub-508ef05ca2d548c1b336a8b1f0f31c83.r2.dev https://media.fundacionseno.org https://pub-e64d42a022df404ab667f9307dd13463.r2.dev https://testing.media.fundacionseno.org https://testing.api.fundacionseno.org",
        "font-src 'self' data:",
        "connect-src 'self' https://sitio-web-testing.fly.dev https://testing.api.fundacionseno.org",
        "frame-src 'self' https://www.google.com https://maps.google.com",
      ],
    },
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
      },
    }),
  ],
})
