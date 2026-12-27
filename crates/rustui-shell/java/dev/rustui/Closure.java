package dev.rustui;

import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;

/** Runs a closure of Rust, as a Runnable or as any other interface. */
public final class Closure implements Runnable, InvocationHandler {
    private final long pointer;

    Closure(long pointer) {
        this.pointer = pointer;
    }

    /** An object of these interfaces whose methods all run the closure. */
    static Object as(Closure closure, String names, ClassLoader loader) throws ClassNotFoundException {
        String[] each = names.split(" ");
        Class<?>[] interfaces = new Class<?>[each.length];
        for (int i = 0; i < each.length; i++) {
            interfaces[i] = Class.forName(each[i], true, loader);
        }
        return Proxy.newProxyInstance(loader, interfaces, closure);
    }

    @Override
    public void run() {
        call("run");
    }

    /** Calls it by hand, with the name that the closure gets and its arguments. */
    public Object call(String name, Object... arguments) {
        return Native.call(pointer, name, arguments);
    }

    @Override
    public Object invoke(Object proxy, Method method, Object[] arguments) {
        if (method.getDeclaringClass() == Object.class) {
            switch (method.getName()) {
                case "equals":
                    return proxy == arguments[0];
                case "hashCode":
                    return System.identityHashCode(proxy);
                default:
                    return "RustUI closure";
            }
        }
        Object result = Native.call(pointer, method.getName(), arguments);
        Class<?> wanted = method.getReturnType();
        if (result != null || !wanted.isPrimitive() || wanted == void.class) {
            return result;
        }
        return wanted == boolean.class ? (Object) false : wanted == long.class ? (Object) 0L : wanted == float.class ? (Object) 0f : (Object) 0;
    }

    @Override
    protected void finalize() {
        Native.free(pointer);
    }
}
