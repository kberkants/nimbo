//! Resim dosyalari: EXIF yonune gore duzeltme, okuma ve WIC ile kodlama.

use std::path::Path;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatBmp, GUID_ContainerFormatJpeg, GUID_ContainerFormatPng,
    GUID_ContainerFormatTiff, GUID_WICPixelFormat24bppBGR, GUID_WICPixelFormat32bppBGRA,
    GUID_WICPixelFormat32bppPBGRA, IWICBitmapFrameDecode, IWICBitmapSource, IWICImagingFactory, WICBitmapCacheOnLoad,
    WICBitmapDitherTypeNone, WICBitmapEncoderNoCache, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeMedianCut,
    WICBitmapTransformFlipHorizontal, WICBitmapTransformFlipVertical, WICBitmapTransformOptions,
    WICBitmapTransformRotate0, WICBitmapTransformRotate90, WICBitmapTransformRotate180, WICBitmapTransformRotate270,
    WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::StructuredStorage::{CreateStreamOnHGlobal, PROPBAG2, PROPVARIANT, PropVariantToUInt16};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{GUID, HSTRING, Interface, PWSTR, Result, w};

pub const ENDINGS: [&str; 14] = ["png", "jpg", "jpeg", "jfif", "bmp", "gif", "ico", "tif", "tiff", "webp", "heic", "heif", "avif", "jxr"];

pub fn factory() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

fn turn(orientation: u16) -> WICBitmapTransformOptions {
    let both = |a: WICBitmapTransformOptions, b: WICBitmapTransformOptions| WICBitmapTransformOptions(a.0 | b.0);
    match orientation {
        2 => WICBitmapTransformFlipHorizontal,
        3 => WICBitmapTransformRotate180,
        4 => WICBitmapTransformFlipVertical,
        5 => both(WICBitmapTransformRotate270, WICBitmapTransformFlipHorizontal),
        6 => WICBitmapTransformRotate90,
        7 => both(WICBitmapTransformRotate90, WICBitmapTransformFlipHorizontal),
        8 => WICBitmapTransformRotate270,
        _ => WICBitmapTransformRotate0,
    }
}

fn orientation(frame: &IWICBitmapFrameDecode) -> u16 {
    let read = || -> Result<u16> {
        unsafe {
            let meta = frame.GetMetadataQueryReader()?;
            let mut v = PROPVARIANT::default();
            meta.GetMetadataByName(w!("System.Photo.Orientation"), &mut v)?;
            PropVariantToUInt16(&v)
        }
    };
    read().unwrap_or(1)
}

pub fn size(p: &IWICBitmapSource) -> Result<(u32, u32)> {
    let (mut w, mut h) = (0, 0);
    unsafe { p.GetSize(&mut w, &mut h)? };
    Ok((w, h))
}

pub fn open(wic: &IWICImagingFactory, file: &Path) -> Result<IWICBitmapSource> {
    unsafe {
        let decoder = wic.CreateDecoderFromFilename(&HSTRING::from(file), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(0)?;
        let turn = turn(orientation(&frame));
        if turn == WICBitmapTransformRotate0 {
            return frame.cast();
        }
        let all = wic.CreateBitmapFromSource(&frame, WICBitmapCacheOnLoad)?;
        let turned = wic.CreateBitmapFlipRotator()?;
        turned.Initialize(&all, turn)?;
        turned.cast()
    }
}

pub fn pixels(wic: &IWICImagingFactory, p: &IWICBitmapSource, most: u32) -> Result<(u32, u32, Vec<u8>)> {
    unsafe {
        let (w, h) = size(p)?;
        let scale = (most as f32 / w.max(h).max(1) as f32).min(1.0);
        let (tw, th) = (((w as f32 * scale) as u32).max(1), ((h as f32 * scale) as u32).max(1));
        let scaler = wic.CreateBitmapScaler()?;
        scaler.Initialize(p, tw, th, WICBitmapInterpolationModeFant)?;
        let conv = wic.CreateFormatConverter()?;
        conv.Initialize(&scaler, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)?;
        let mut px = vec![0u8; tw as usize * th as usize * 4];
        conv.CopyPixels(std::ptr::null(), tw * 4, &mut px)?;
        Ok((tw, th, px))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Png,
    Jpeg,
    Bmp,
    Tiff,
}

impl Format {
    fn container(self) -> GUID {
        match self {
            Format::Png => GUID_ContainerFormatPng,
            Format::Jpeg => GUID_ContainerFormatJpeg,
            Format::Bmp => GUID_ContainerFormatBmp,
            Format::Tiff => GUID_ContainerFormatTiff,
        }
    }

    fn see_through(self) -> bool {
        matches!(self, Format::Png | Format::Tiff)
    }
}

const JPEG_QUALITY: f32 = 0.92;

fn on_white(px: &[u8]) -> Vec<u8> {
    px.chunks_exact(4).flat_map(|p| [0, 1, 2].map(|i| p[i].saturating_add(255 - p[3]))).collect()
}

pub fn encode(wic: &IWICImagingFactory, w: u32, h: u32, px: &[u8], to: Format) -> Result<Vec<u8>> {
    unsafe {
        let solid = !to.see_through() || px.chunks_exact(4).all(|p| p[3] == 0xFF);
        let source: IWICBitmapSource = if solid {
            wic.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat24bppBGR, w * 3, &on_white(px))?.cast()?
        } else {
            let all = wic.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppPBGRA, w * 4, px)?;
            let conv = wic.CreateFormatConverter()?;
            conv.Initialize(&all, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)?;
            conv.cast()?
        };
        let stream = CreateStreamOnHGlobal(Default::default(), true)?;
        let encoder = wic.CreateEncoder(&to.container(), std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let (mut page, mut options) = (None, None);
        encoder.CreateNewFrame(&mut page, &mut options)?;
        let page = page.ok_or_else(windows::core::Error::empty)?;
        if let (Format::Jpeg, Some(o)) = (to, &options) {
            let mut name: Vec<u16> = w!("ImageQuality").as_wide().iter().copied().chain([0]).collect();
            let quality = PROPBAG2 { pstrName: PWSTR(name.as_mut_ptr()), ..Default::default() };
            o.Write(1, &quality, &VARIANT::from(JPEG_QUALITY))?;
        }
        page.Initialize(options.as_ref())?;
        page.SetSize(w, h)?;
        page.WriteSource(&source, std::ptr::null())?;
        page.Commit()?;
        encoder.Commit()?;
        read_all(&stream)
    }
}

unsafe fn read_all(stream: &IStream) -> Result<Vec<u8>> {
    unsafe {
        let mut about = STATSTG::default();
        stream.Stat(&mut about, STATFLAG_NONAME)?;
        let mut out = vec![0u8; about.cbSize as usize];
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut read = 0;
        stream.Read(out.as_mut_ptr().cast(), out.len() as u32, Some(&mut read)).ok()?;
        out.truncate(read as usize);
        Ok(out)
    }
}
