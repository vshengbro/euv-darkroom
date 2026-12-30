// Pull a single layer per worker request. Transferred buffers never alias WASM memory.
export async function encodeGif(width, height, count, delay, readFrame) {
  const worker = new Worker(new URL('./gif-worker.js', document.baseURI), {
    type: 'module',
  });
  let timer;
  try {
    return await new Promise((resolve, reject) => {
      const reset = () => {
        clearTimeout(timer);
        timer = setTimeout(
          () => reject('帧动画导出超时，请缩小画布后重试'),
          120000,
        );
      };
      let sent = 0;
      worker.onerror = (event) => {
        event.preventDefault();
        reject('无法启动帧动画编码器，请检查网页资源');
      };
      worker.onmessageerror = () => reject('帧动画数据传输失败');
      worker.onmessage = ({ data }) => {
        try {
          if (data.error) return reject(data.error);
          if (
            data.bytes instanceof Uint8Array &&
            data.bytes.length &&
            sent === count
          ) {
            return resolve(data.bytes);
          }
          if (data.next !== sent || sent >= count)
            return reject('帧动画序列错误');
          const frame = readFrame(sent++);
          worker.postMessage(frame, [
            frame[0].buffer,
            frame[1].buffer,
            frame[2].buffer,
          ]);
          reset();
        } catch (error) {
          reject(error);
        }
      };
      reset();
      worker.postMessage({ width, height, count, delay });
    });
  } finally {
    clearTimeout(timer);
    worker.terminate();
  }
}
