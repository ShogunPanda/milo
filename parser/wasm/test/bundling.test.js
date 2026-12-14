import assert from 'node:assert/strict'
import { it } from 'node:test'
import { createParser, setup } from './helpers.js'

for (const folder of ['package', 'package-cjs']) {
  const src = `../../../dist/wasm/release/${folder}/src`
  const runtime = await import(`${src}/runtime.js`)
  const bundled = await import(`${src}/${process.env.MILO_VARIANT}/bundle.js`)
  const unbundled = await import(`${src}/${process.env.MILO_VARIANT}/index.js`)

  it(`${folder} runtime accepts a precompiled module`, t => {
    const { parser, parse, headers } = createParser(t, env => runtime.setup(unbundled.wasmModule, env))

    parse('HTTP/1.1 204 No Content\r\n\r\n')
    assert.equal(headers.length, 1)
    assert.equal(headers[0].parser, parser)
  })

  it(`${folder} exposes both APIs through the shared runtime`, () => {
    for (const entry of [bundled, unbundled]) {
      assert.equal(entry.noop, runtime.noop)
      assert.equal(entry.setup().version.raw, setup().version.raw)
      assert.equal(entry.simple({ maxSpans: 2 }).maxSpans, 2)
    }
  })
}
