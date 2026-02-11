// PDF to image renderer using pdfjs-dist
// Dynamically imported so it doesn't affect bundle size until needed

export async function renderPdfToImages(pdfData: Uint8Array): Promise<Uint8Array[]> {
  const pdfjsLib = await import('pdfjs-dist');

  // Set worker source
  pdfjsLib.GlobalWorkerOptions.workerSrc = new URL(
    'pdfjs-dist/build/pdf.worker.min.mjs',
    import.meta.url,
  ).toString();

  const pdf = await pdfjsLib.getDocument({ data: pdfData }).promise;
  const images: Uint8Array[] = [];

  for (let i = 1; i <= pdf.numPages; i++) {
    const page = await pdf.getPage(i);
    const scale = 2; // 2x for better quality
    const viewport = page.getViewport({ scale });

    const canvas = document.createElement('canvas');
    canvas.width = viewport.width;
    canvas.height = viewport.height;
    const ctx = canvas.getContext('2d')!;

    await page.render({ canvasContext: ctx, viewport, canvas } as any).promise;

    // Convert canvas to PNG blob
    const blob = await new Promise<Blob>((resolve) => {
      canvas.toBlob((b) => resolve(b!), 'image/png');
    });

    const arrayBuffer = await blob.arrayBuffer();
    images.push(new Uint8Array(arrayBuffer));
  }

  return images;
}
