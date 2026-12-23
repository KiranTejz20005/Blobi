//! Pictures: decoded by Windows, uploaded to the graphics device the first time they are painted.
use super::device::Device;
use base64::Engine;
use std::cell::RefCell;
use std::rc::{Rc, Weak};
use windows::core::{Error, Result, GUID};
use windows::Win32::Foundation::{E_INVALIDARG, GENERIC_WRITE};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

/// Premultiplied BGRA rows, top first, no padding.
#[derive(Clone, PartialEq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

pub struct Image {
    pub width: f32,
    pub height: f32,
    pixels: Pixels,
    /// The upload, and which device it belongs to.
    bitmap: RefCell<Option<(u64, ID2D1Bitmap1)>>,
}

thread_local! {
    /// Images with a copy on a graphics device, which that copy keeps alive.
    static LOADED: RefCell<Vec<Weak<Image>>> = const { RefCell::new(Vec::new()) };
}

fn wic() -> Result<IWICImagingFactory> {
    // SAFETY: standard in-process COM creation; the UI thread has COM initialised.
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

impl Pixels {
    /// PNG, JPEG, WebP, ICO… anything Windows can decode, no larger than `max` on a side.
    pub fn decode(bytes: &[u8], max: u32) -> Result<Pixels> {
        // SAFETY: the stream borrows `bytes`, which outlives it; buffer sizes match what is copied.
        unsafe {
            let wic = wic()?;
            let stream = wic.CreateStream()?;
            stream.InitializeFromMemory(bytes)?;
            let decoder = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
            let frame = decoder.GetFrame(0)?;
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h)?;
            if w == 0 || h == 0 {
                return Err(Error::from(E_INVALIDARG));
            }
            let mut source: IWICBitmapSource = windows::core::Interface::cast(&frame)?;
            if w.max(h) > max {
                let scale = max as f32 / w.max(h) as f32;
                (w, h) = (((w as f32 * scale) as u32).max(1), ((h as f32 * scale) as u32).max(1));
                let scaler = wic.CreateBitmapScaler()?;
                scaler.Initialize(&source, w, h, WICBitmapInterpolationModeFant)?;
                source = windows::core::Interface::cast(&scaler)?;
            }
            let converter = wic.CreateFormatConverter()?;
            converter.Initialize(&source, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let mut data = vec![0u8; (w * h * 4) as usize];
            converter.CopyPixels(std::ptr::null(), w * 4, &mut data)?;
            Ok(Pixels { width: w, height: h, data })
        }
    }

    /// Writes a PNG with straight alpha.
    pub fn save_png(&self, path: &std::path::Path) -> Result<()> {
        // SAFETY: buffer length is exactly height * stride.
        unsafe {
            let wic = wic()?;
            let stream = wic.CreateStream()?;
            stream.InitializeFromFilename(&windows::core::HSTRING::from(path.as_os_str()), GENERIC_WRITE.0)?;
            let encoder = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.ok_or_else(|| Error::from(E_INVALIDARG))?;
            frame.Initialize(None)?;
            frame.SetSize(self.width, self.height)?;
            let bitmap = wic.CreateBitmapFromMemory(self.width, self.height, &GUID_WICPixelFormat32bppPBGRA, self.width * 4, &self.data)?;
            let converter = wic.CreateFormatConverter()?;
            converter.Initialize(&bitmap, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let mut format: GUID = GUID_WICPixelFormat32bppBGRA;
            frame.SetPixelFormat(&mut format)?;
            frame.WriteSource(&converter, std::ptr::null())?;
            frame.Commit()?;
            encoder.Commit()
        }
    }
}

impl Image {
    pub fn new(pixels: Pixels) -> Rc<Image> {
        Rc::new(Image { width: pixels.width as f32, height: pixels.height as f32, pixels, bitmap: RefCell::default() })
    }

    pub fn decode(bytes: &[u8]) -> Option<Rc<Image>> {
        Pixels::decode(bytes, 640).ok().map(Image::new)
    }

    /// `data:image/png;base64,…`, as the backend sends covers and icons.
    pub fn from_data_url(url: &str) -> Option<Rc<Image>> {
        let (_, body) = url.strip_prefix("data:")?.split_once("base64,")?;
        Image::decode(&base64::engine::general_purpose::STANDARD.decode(body.trim()).ok()?)
    }

    pub fn pixels(&self) -> &Pixels {
        &self.pixels
    }

    pub(crate) fn bitmap(self: &Rc<Self>, device: &Device, ctx: &ID2D1DeviceContext) -> Option<ID2D1Bitmap1> {
        let mut slot = self.bitmap.borrow_mut();
        if let Some((id, b)) = &*slot {
            if *id == device.id {
                return Some(b.clone());
            }
        }
        let props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
        let size = D2D_SIZE_U { width: self.pixels.width, height: self.pixels.height };
        // SAFETY: the data is height * pitch bytes and is copied by the call.
        let b = unsafe { ctx.CreateBitmap(size, Some(self.pixels.data.as_ptr().cast()), self.pixels.width * 4, &props) }.ok()?;
        if slot.replace((device.id, b.clone())).is_none() {
            LOADED.with_borrow_mut(|l| {
                // Covers and frames come and go: the list forgets them as it grows.
                if l.len() == l.capacity() {
                    l.retain(|i| i.strong_count() > 0);
                }
                l.push(Rc::downgrade(self));
            });
        }
        Some(b)
    }

    /// Drops every image's copy on this device, before letting go of the device itself.
    pub fn unload_all(device: &Device) {
        LOADED.with_borrow_mut(|l| {
            l.retain(|i| {
                let Some(i) = i.upgrade() else { return false };
                let mut slot = i.bitmap.borrow_mut();
                if slot.as_ref().is_some_and(|s| s.0 == device.id) {
                    *slot = None;
                }
                slot.is_some()
            })
        });
    }
}
