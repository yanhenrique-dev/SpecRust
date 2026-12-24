#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(i32, counter)]
        #[qproperty(QString, message)]
        #[namespace = "spectacle_spike"]
        type Bridge = super::BridgeRust;

        #[qinvokable]
        fn increment(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "reportReady"]
        fn report_ready(&self, counter: i32);
    }
}

use core::pin::Pin;
use cxx_qt_lib::QString;

#[derive(Default)]
pub struct BridgeRust {
    counter: i32,
    message: QString,
}

impl qobject::Bridge {
    pub fn increment(mut self: Pin<&mut Self>) {
        let next = *self.counter() + 1;
        self.as_mut().set_counter(next);
        self.as_mut()
            .set_message(QString::from(format!("contador atualizado para {next}")));
    }

    pub fn report_ready(&self, counter: i32) {
        println!("SPIKE_READY qml=loaded rust_object=reachable counter={counter}");
    }
}
