//! Loads data with the session of Apple's systems, which brings TLS, proxies,
//! HTTP/3 and a cache on disk, and nothing to ship with the app.

use crate::pasteboard::{string, text};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use rustui_core::platform::{self, Answer, CachePolicy, UrlError, UrlErrorKind, UrlRequest, UrlResponse};
use std::cell::{Cell, OnceCell};
use std::ffi::c_void;

#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {}

pub fn connect() {
    platform::set_fetch(fetch);
}

/// A folder of this app where the system may delete things when space is short.
fn cache_folder() -> Option<Retained<AnyObject>> {
    const CACHES: usize = 13;
    const USER: usize = 1;
    // SAFETY: Foundation's objects, which are always there. The list of folders has
    // one, as `inDomains` asks for that of the user.
    unsafe {
        let files: *mut AnyObject = msg_send![class!(NSFileManager), defaultManager];
        let urls: *mut AnyObject = msg_send![files, URLsForDirectory: CACHES, inDomains: USER];
        let caches: *mut AnyObject = msg_send![urls, firstObject];
        // Apps on a Mac share the folder.
        let process: *mut AnyObject = msg_send![class!(NSProcessInfo), processInfo];
        let name = text(msg_send![process, processName]).unwrap_or_default();
        msg_send![caches, URLByAppendingPathComponent: string(&format!("{name}/images")).as_deref()]
    }
}
fn session() -> Option<Retained<AnyObject>> {
    thread_local! {
        static SESSION: OnceCell<Option<Retained<AnyObject>>> = const { OnceCell::new() };
    }
    let make = || {
        // SAFETY: Foundation's objects with the arguments that it declares. What
        // `init` returns belongs to the caller.
        unsafe {
            let configuration: *mut AnyObject = msg_send![class!(NSURLSessionConfiguration), defaultSessionConfiguration];
            let cache: *mut AnyObject = msg_send![class!(NSURLCache), alloc];
            let cache: *mut AnyObject =
                msg_send![cache, initWithMemoryCapacity: 16usize << 20, diskCapacity: 256usize << 20, directoryURL: cache_folder().as_deref()];
            let cache = Retained::from_raw(cache);
            let _: () = msg_send![configuration, setURLCache: cache.as_deref()];
            msg_send![class!(NSURLSession), sessionWithConfiguration: configuration]
        }
    };
    SESSION.with(|s| s.get_or_init(make).clone())
}

fn fetch(request: &UrlRequest, answer: Answer) -> Box<dyn FnOnce()> {
    let nothing = Box::new(|| {});
    let failed = |answer: Answer| answer(Err(UrlError { kind: UrlErrorKind::Other, message: "The request cannot be sent".into() }));
    // SAFETY: the class methods take NSStrings and return objects or null. The
    // session copies the block, and calls it once, with objects or null, on a
    // thread of its own: all that it has is an `Answer`, which can go there.
    unsafe {
        let url: Option<Retained<AnyObject>> = msg_send![class!(NSURL), URLWithString: string(&request.url).as_deref()];
        let (Some(url), Some(session)) = (url, session()) else {
            answer(Err(UrlError { kind: UrlErrorKind::BadUrl, message: format!("{:?} is not an address", request.url) }));
            return nothing;
        };
        let policy: usize = match request.cache_policy {
            CachePolicy::UseProtocolCachePolicy => 0,
            CachePolicy::ReloadIgnoringLocalCacheData => 1,
            CachePolicy::ReturnCacheDataElseLoad => 2,
            CachePolicy::ReturnCacheDataDontLoad => 3,
        };
        let own: Option<Retained<AnyObject>> =
            msg_send![class!(NSMutableURLRequest), requestWithURL: &*url, cachePolicy: policy, timeoutInterval: request.timeout.as_secs_f64()];
        let Some(own) = own else {
            failed(answer);
            return nothing;
        };
        let _: () = msg_send![&*own, setHTTPMethod: string(&request.method).as_deref()];
        if let Some(body) = &request.body {
            let data: Retained<AnyObject> = msg_send![class!(NSData), dataWithBytes: body.as_ptr().cast::<c_void>(), length: body.len()];
            let _: () = msg_send![&*own, setHTTPBody: &*data];
        }
        for (name, value) in &request.headers {
            let _: () = msg_send![&*own, setValue: string(value).as_deref(), forHTTPHeaderField: string(name).as_deref()];
        }
        let answer = sendable(Cell::new(Some(answer)));
        let done = RcBlock::new(move |data: *mut AnyObject, response: *mut AnyObject, error: *mut AnyObject| {
            if let Some(answer) = answer.take() {
                answer(result(data, response, error));
            }
        });
        let task: Option<Retained<AnyObject>> = msg_send![&*session, dataTaskWithRequest: &*own, completionHandler: &*done];
        let Some(task) = task else { return nothing };
        let _: () = msg_send![&*task, resume];
        Box::new(move || {
            let _: () = msg_send![&*task, cancel];
        })
    }
}

/// Has the compiler check that something can go to another thread, as blocks do
/// not ask for that.
fn sendable<T: Send>(value: T) -> T {
    value
}

/// # Safety
/// With an NSData, an NSURLResponse and an NSError, each of which can be null.
unsafe fn result(data: *mut AnyObject, response: *mut AnyObject, error: *mut AnyObject) -> Result<(Vec<u8>, UrlResponse), UrlError> {
    // SAFETY: as the caller says; the classes have these properties.
    unsafe {
        if !error.is_null() {
            let code: isize = msg_send![error, code];
            let kind = match code {
                -1000 | -1002 => UrlErrorKind::BadUrl,
                -1001 => UrlErrorKind::TimedOut,
                -1009 => UrlErrorKind::NotConnectedToInternet,
                _ => UrlErrorKind::Other,
            };
            return Err(UrlError { kind, message: text(msg_send![error, localizedDescription]).unwrap_or_default() });
        }
        let Some(response) = response.as_ref() else {
            return Err(UrlError { kind: UrlErrorKind::Other, message: "The server did not answer".into() });
        };
        let url: *mut AnyObject = msg_send![response, URL];
        let mut about =
            UrlResponse { url: url.as_ref().and_then(|u| text(msg_send![u, absoluteString])).unwrap_or_default(), status_code: 200, headers: Vec::new() };
        let is_http: bool = msg_send![response, isKindOfClass: class!(NSHTTPURLResponse)];
        if is_http {
            let status: isize = msg_send![response, statusCode];
            about.status_code = status.try_into().unwrap_or_default();
            let fields: *mut AnyObject = msg_send![response, allHeaderFields];
            let names: *mut AnyObject = msg_send![fields, allKeys];
            let count: usize = msg_send![names, count];
            for i in 0..count {
                let name: *mut AnyObject = msg_send![names, objectAtIndex: i];
                about.headers.extend(text(name).zip(text(msg_send![fields, objectForKey: name])));
            }
        }
        let Some(data) = data.as_ref() else { return Ok((Vec::new(), about)) };
        let (bytes, length): (*const c_void, usize) = (msg_send![data, bytes], msg_send![data, length]);
        Ok((if bytes.is_null() { Vec::new() } else { std::slice::from_raw_parts(bytes.cast::<u8>(), length).to_vec() }, about))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::channel;

    #[test]
    fn data_comes_from_a_server_and_then_from_the_cache() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/", server.local_addr().unwrap());
        let served = std::thread::spawn(move || {
            let mut paths = Vec::new();
            for stream in server.incoming().take(3) {
                let mut stream = stream.unwrap();
                let mut request = String::new();
                // What is sent comes after the head.
                while !request.ends_with(if request.starts_with("POST") { "}" } else { "\r\n\r\n" }) {
                    let mut part = [0; 2048];
                    let length = stream.read(&mut part).unwrap();
                    request += &String::from_utf8_lossy(&part[..length]);
                }
                let found = request.starts_with("GET /here");
                let sent = request.starts_with("POST /here") && request.ends_with("{\"a\":1}");
                let (status, body) = if found || sent { ("200 OK", if sent { "taken" } else { "data" }) } else { ("404 Not Found", "") };
                let head = format!("HTTP/1.1 {status}\r\nCache-Control: max-age=600\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                stream.write_all((head + body).as_bytes()).unwrap();
                paths.push((found, request.contains("X-Test: yes")));
            }
            paths
        });
        let load = |request: UrlRequest| {
            let (send, receive) = channel();
            let _stop = fetch(&request, Box::new(move |r| send.send(r).unwrap()));
            receive.recv().unwrap()
        };
        // The port is part of the address, so that no other test run cached it.
        let here = UrlRequest(format!("{address}here")).header("X-Test", "yes");
        let data = |request: UrlRequest| load(request).map(|(data, _)| data);
        assert_eq!(data(here.clone()), Ok(b"data".to_vec()));
        let (_, missing) = load(UrlRequest(format!("{address}gone"))).unwrap();
        assert_eq!((missing.status_code, missing.is_success(), missing.header("cache-control")), (404, false, Some("max-age=600")));
        // Not to the same address, whose data would count as old then.
        assert_eq!(data(UrlRequest(format!("{address}here/new")).header("X-Test", "yes").method("POST").body("{\"a\":1}")), Ok(b"taken".to_vec()));
        assert_eq!(served.join().unwrap(), [(true, true), (false, false), (false, true)]);
        // The server is gone now.
        assert_eq!(data(here.clone().cache_policy(CachePolicy::ReturnCacheDataDontLoad)), Ok(b"data".to_vec()));
        assert!(load(here.cache_policy(CachePolicy::ReloadIgnoringLocalCacheData)).is_err());
        assert_eq!(load(UrlRequest("not an address")).unwrap_err().kind, UrlErrorKind::BadUrl);
    }
}
