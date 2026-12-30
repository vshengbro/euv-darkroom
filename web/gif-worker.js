import init, { WebStudio } from './euv_darkroom.js';

self.onmessage = async ({ data: { width, height, count, delay } }) => {
  try {
    await init();
    let index = 0;
    const read = () =>
      new Promise((resolve, reject) => {
        self.onmessage = ({ data }) => resolve(data);
        self.onmessageerror = () => reject('帧动画数据传输失败');
        self.postMessage({ next: index++ });
      });
    const bytes = await WebStudio.encode_gif(width, height, count, delay, read);
    self.postMessage({ bytes }, [bytes.buffer]);
  } catch (error) {
    self.postMessage({ error: String(error) });
  }
};
