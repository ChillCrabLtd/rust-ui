//! Loads data with the session of Apple's systems, which brings TLS, proxies,
//! HTTP/3 and a cache on disk, and nothing to ship with the app.

use crate::pasteboard::{string, text};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use rustui_core::platform::{self, Answer, CachePolicy, UrlRequest};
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
    // SAFETY: as below.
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
    // SAFETY: plain Foundation calls on live objects. Messages to null do nothing.
    let make = || unsafe {
        let configuration: *mut AnyObject = msg_send![class!(NSURLSessionConfiguration), defaultSessionConfiguration];
        let cache: *mut AnyObject = msg_send![class!(NSURLCache), alloc];
        let cache: *mut AnyObject =
            msg_send![cache, initWithMemoryCapacity: 16usize << 20, diskCapacity: 256usize << 20, directoryURL: cache_folder().as_deref()];
        let cache = Retained::from_raw(cache);
        let _: () = msg_send![configuration, setURLCache: cache.as_deref()];
        msg_send![class!(NSURLSession), sessionWithConfiguration: configuration]
    };
    SESSION.with(|s| s.get_or_init(make).clone())
}

fn fetch(request: &UrlRequest, answer: Answer) -> Box<dyn FnOnce()> {
    let nothing = Box::new(|| {});
    // SAFETY: the class methods take NSStrings and return objects or null. The
    // block is copied by the session, and called once with objects or null.
    unsafe {
        let url: Option<Retained<AnyObject>> = msg_send![class!(NSURL), URLWithString: string(&request.url).as_deref()];
        let (Some(url), Some(session)) = (url, session()) else {
            answer(Err(format!("{:?} is not an address", request.url)));
            return nothing;
        };
        let policy: usize = match request.cache_policy {
            CachePolicy::UseProtocolCachePolicy => 0,
            CachePolicy::ReloadIgnoringLocalCacheData => 1,
            CachePolicy::ReturnCacheDataElseLoad => 2,
            CachePolicy::ReturnCacheDataDontLoad => 3,
        };
        let own: Option<Retained<AnyObject>> = msg_send![class!(NSMutableURLRequest), requestWithURL: &*url, cachePolicy: policy, timeoutInterval: 60.0f64];
        let Some(own) = own else { return nothing };
        for (name, value) in &request.headers {
            let _: () = msg_send![&*own, setValue: string(value).as_deref(), forHTTPHeaderField: string(name).as_deref()];
        }
        let answer = Cell::new(Some(answer));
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

/// # Safety
/// With an NSData, an NSURLResponse and an NSError, each of which can be null.
unsafe fn result(data: *mut AnyObject, response: *mut AnyObject, error: *mut AnyObject) -> Result<Vec<u8>, String> {
    unsafe {
        if !error.is_null() {
            return Err(text(msg_send![error, localizedDescription]).unwrap_or_default());
        }
        let is_http: bool = msg_send![response, isKindOfClass: class!(NSHTTPURLResponse)];
        if is_http {
            let status: isize = msg_send![response, statusCode];
            if !(200..300).contains(&status) {
                let words = text(msg_send![class!(NSHTTPURLResponse), localizedStringForStatusCode: status]).unwrap_or_default();
                return Err(format!("{status} {words}"));
            }
        }
        let (bytes, length): (*const c_void, usize) = (msg_send![data, bytes], msg_send![data, length]);
        Ok(if bytes.is_null() { Vec::new() } else { std::slice::from_raw_parts(bytes.cast::<u8>(), length).to_vec() })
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
            for stream in server.incoming().take(2) {
                let mut stream = stream.unwrap();
                let mut request = [0; 2048];
                let length = stream.read(&mut request).unwrap();
                let request = String::from_utf8_lossy(&request[..length]).to_string();
                let found = request.starts_with("GET /here");
                let (status, body) = if found { ("200 OK", "data") } else { ("404 Not Found", "") };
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
        assert_eq!(load(here.clone()), Ok(b"data".to_vec()));
        assert!(load(UrlRequest(format!("{address}gone"))).unwrap_err().starts_with("404"));
        assert_eq!(served.join().unwrap(), [(true, true), (false, false)]);
        // The server is gone now.
        assert_eq!(load(here.clone().cache_policy(CachePolicy::ReturnCacheDataDontLoad)), Ok(b"data".to_vec()));
        assert!(load(here.cache_policy(CachePolicy::ReloadIgnoringLocalCacheData)).is_err());
        assert!(load(UrlRequest("not an address")).is_err());
    }
}
