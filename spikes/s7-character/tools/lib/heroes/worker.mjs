// Makes one hero on a thread of its own: it takes half a minute, and there are four of them.
import { parentPort, workerData } from 'node:worker_threads'
import { heroFile } from './index.mjs'

parentPort.postMessage(heroFile(workerData.pin, workerData.folder))
